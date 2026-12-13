//! Devices: what AMD kernel code depends on (gcnArchName, wave size, major and minor) comes from the kernel
//! architecture's profile; everything else comes from the CUDA device (name, multiprocessors, shared memory,
//! limits, memory, clocks, PCI location), unless `ZLOCM_ARCH` is set, which makes devices report that
//! architecture's whole profile (name, CUs, LDS, registers and thread limits of an AMD Instinct device).

use super::ctx::{self, cu, tri};
use std::cell::RefCell;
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
    if ctx::native() {
        let d = tri!(ctx::initialized());
        if name.is_null() || len <= 0 {
            return hipErrorInvalidValue;
        }
        cu!((d.cuDeviceGetName)(name, len, device));
        return hipSuccess;
    }
    write_str(name, len, ctx::profile().device.marketing_name)
}

/// The CUDA device's name.
fn cuda_name(d: &zlocm_cuda::Driver, device: c_int) -> Result<String, hipError_t> {
    let mut buf = [0 as c_char; 256];
    ctx::check(unsafe { (d.cuDeviceGetName)(buf.as_mut_ptr(), buf.len() as c_int, device) })?;
    // SAFETY: CUDA writes a terminated string into the buffer.
    Ok(unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned())
}

pub unsafe fn hipDeviceTotalMem(bytes: *mut usize, device: hipDevice_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceTotalMem_v2)(bytes, device));
    hipSuccess
}

pub fn hipDeviceSynchronize() -> hipError_t {
    tri!(super::capture::during_capture());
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

/// HIP's range, as CLR's: low (1) to high (-1); either pointer may be null.
pub unsafe fn hipDeviceGetStreamPriorityRange(least: *mut c_int, greatest: *mut c_int) -> hipError_t {
    tri!(ctx::bind());
    if !least.is_null() {
        unsafe { least.write(1) };
    }
    if !greatest.is_null() {
        unsafe { greatest.write(-1) };
    }
    hipSuccess
}

pub unsafe fn hipDeviceCanAccessPeer(canAccessPeer: *mut c_int, deviceId: c_int, peerDeviceId: c_int) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceCanAccessPeer)(canAccessPeer, deviceId, peerDeviceId));
    hipSuccess
}

/// The stand-ins for the HDP flush registers of each device (`hdpMemFlushCntl`, `hdpRegFlushCntl`).
static HDP_FLUSH: [std::sync::atomic::AtomicU32; 128] = [const { std::sync::atomic::AtomicU32::new(0) }; 128];

/// The CUs of a device before any global CU mask (CLR's `maxPhysicalComputeUnits_`): the GPU's SMs, or the
/// profile's CUs.
pub(crate) fn physical_compute_units(device: c_int) -> Result<c_int, hipError_t> {
    if ctx::native() {
        ctx::attribute(device, attr::MULTIPROCESSOR_COUNT)
    } else {
        Ok(ctx::profile().device.compute_units.unwrap_or(256) as c_int)
    }
}

thread_local! {
    static PROPERTIES: RefCell<Vec<(c_int, hipDeviceProp_tR0600)>> = const { RefCell::new(Vec::new()) };
}

/// The device's static properties and the CUs left by the current global mask.
pub fn properties(device: c_int) -> Result<hipDeviceProp_tR0600, hipError_t> {
    let cached = PROPERTIES.with_borrow(|all| all.iter().find(|(id, _)| *id == device).map(|(_, props)| *props));
    let mut props = match cached {
        Some(props) => props,
        None => {
            let props = query_properties(device)?;
            PROPERTIES.with_borrow_mut(|all| all.push((device, props)));
            props
        }
    };
    // CLR reports the CUs ROC_GLOBAL_CU_MASK leaves (`imp::cumask`).
    props.multiProcessorCount = super::cumask::reported_cus(props.multiProcessorCount as usize) as c_int;
    Ok(props)
}

/// Reads the device's static properties from the profile and the CUDA device.
fn query_properties(device: c_int) -> Result<hipDeviceProp_tR0600, hipError_t> {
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
    let native = ctx::native();
    let name = if native { cuda_name(d, device)? } else { profile.device.marketing_name.into() };
    copy(&mut p.name, &name);
    copy(&mut p.gcnArchName, profile.device.gcn_arch_name);
    unsafe {
        (d.cuDeviceTotalMem_v2)(&mut p.totalGlobalMem, device);
        (d.cuDeviceGetUuid_v2)((&raw mut p.uuid).cast(), device);
    }
    // Architecture: what kernels compiled for it may assume.
    p.warpSize = profile.wave_size as c_int;
    // LDS: the architecture's, though a GPU's blocks may have less (a workgroup needing more has its LDS in
    // global memory). Kernels compiled for the architecture are sized to it, and programs check them against it.
    p.sharedMemPerBlock = profile.lds_per_workgroup as usize;
    p.sharedMemPerBlockOptin = p.sharedMemPerBlock;
    p.maxSharedMemoryPerMultiProcessor = p.sharedMemPerBlock;
    p.sharedMemPerMultiprocessor = p.sharedMemPerBlock;
    if native {
        // The GPU's own limits.
        p.multiProcessorCount = physical_compute_units(device)?;
        p.maxThreadsPerBlock = a(attr::MAX_THREADS_PER_BLOCK)?;
        p.maxThreadsDim = [a(attr::MAX_BLOCK_DIM_X)?, a(attr::MAX_BLOCK_DIM_Y)?, a(attr::MAX_BLOCK_DIM_Z)?];
        p.maxGridSize = [a(attr::MAX_GRID_DIM_X)?, a(attr::MAX_GRID_DIM_Y)?, a(attr::MAX_GRID_DIM_Z)?];
        p.maxThreadsPerMultiProcessor = a(attr::MAX_THREADS_PER_MULTIPROCESSOR)?;
        p.maxBlocksPerMultiProcessor = a(attr::MAX_BLOCKS_PER_MULTIPROCESSOR)?;
        p.regsPerBlock = a(attr::MAX_REGISTERS_PER_BLOCK)?;
        p.regsPerMultiprocessor = a(attr::MAX_REGISTERS_PER_MULTIPROCESSOR)?;
    } else {
        p.multiProcessorCount = physical_compute_units(device)?;
        p.maxThreadsPerBlock = 1024;
        p.maxThreadsDim = [1024, 1024, 1024];
        p.maxGridSize = [i32::MAX, 65536, 65536];
        p.maxThreadsPerMultiProcessor = 2048;
        // As AMD's runtime counts them: a wave a block; registers of a SIMD's VGPRs times 4 SIMDs times the lanes.
        p.maxBlocksPerMultiProcessor = p.maxThreadsPerMultiProcessor / p.warpSize;
        p.regsPerBlock = (profile.vgprs * 4 * profile.wave_size) as c_int;
        p.regsPerMultiprocessor = p.regsPerBlock;
    }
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
    // AMD's runtime reports a 1 GHz instruction timestamp (CLR's timeStampFrequency_); s_memtime counts at it.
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
    // HDP flush registers: AMD's host data path needs a write to one after the host writes device memory through
    // the BAR; NVIDIA's needs none, so they are words of zlocm's own that writes to change nothing.
    let hdp = &HDP_FLUSH[2 * (device as usize % 64)..];
    (p.hdpMemFlushCntl, p.hdpRegFlushCntl) = (hdp[0].as_ptr(), hdp[1].as_ptr());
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
    // Texture and surface limits stay 0: the kernel architectures have no image instructions. Preemption,
    // persisting L2, access-policy windows, the precision ratio and (with a profile) reserved shared memory are 0
    // as AMD's runtime reports them.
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
        hipDeviceAttributeMultiprocessorCount => p.multiProcessorCount,
        hipDeviceAttributePhysicalMultiProcessorCount => tri!(physical_compute_units(deviceId)),
        hipDeviceAttributeComputeMode => p.computeMode,
        hipDeviceAttributeComputePreemptionSupported => p.computePreemptionSupported,
        hipDeviceAttributeL2CacheSize => p.l2CacheSize,
        crate::prefetch::DEVICE_ATTRIBUTE => tri!(crate::prefetch::max_regions(deviceId)) as c_int,
        hipDeviceAttributeLocalL1CacheSupported => p.localL1CacheSupported,
        hipDeviceAttributeLuidDeviceNodeMask => p.luidDeviceNodeMask as c_int,
        // As CLR's: the register's address, written over `pi` and the int after it.
        hipDeviceAttributeHdpMemFlushCntl | hipDeviceAttributeHdpRegFlushCntl => {
            let at = if attr == hipDeviceAttributeHdpMemFlushCntl { p.hdpMemFlushCntl } else { p.hdpRegFlushCntl };
            // SAFETY: CLR's contract: `pi` has room for a pointer.
            unsafe { std::ptr::from_mut(pi).cast::<*mut c_uint>().write_unaligned(at) };
            return hipSuccess;
        }
        hipDeviceAttributeMaxThreadsPerMultiProcessor => p.maxThreadsPerMultiProcessor,
        hipDeviceAttributeComputeCapabilityMajor => p.major,
        hipDeviceAttributeComputeCapabilityMinor => p.minor,
        hipDeviceAttributeMultiGpuBoardGroupID => p.multiGpuBoardGroupID,
        hipDeviceAttributePciBusId => p.pciBusID,
        hipDeviceAttributeConcurrentKernels => p.concurrentKernels,
        hipDeviceAttributePciDeviceId => p.pciDeviceID,
        hipDeviceAttributePciDomainID => p.pciDomainID,
        // The real GPU's chip is not an AMD one: 0, as for a profile that does not know its chip.
        hipDeviceAttributePciChipId if ctx::native() => 0,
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
        hipDeviceAttributeNumberOfXccs if ctx::native() => 1,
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

/// The link between two distinct devices, as CLR's (hip_peer.cpp, `roc::Device::findLinkInfo`) reads it from HSA:
/// with a link, one hop (ROCr reports at most one) of type `HSA_AMD_LINK_INFO_TYPE_XGMI` (4) when the devices are
/// joined by NVLink (the only peer link with native atomics), else `HSA_AMD_LINK_INFO_TYPE_PCIE` (2); without one
/// (no peer access), no hop and type -1.
pub fn hipExtGetLinkTypeAndHopCount(
    device1: c_int,
    device2: c_int,
    linktype: Option<&mut u32>,
    hopcount: Option<&mut u32>,
) -> hipError_t {
    let Some(linktype) = linktype else { return hipErrorInvalidValue };
    let Some(hopcount) = hopcount else { return hipErrorInvalidValue };
    if device1 == device2 || device1 < 0 || device2 < 0 {
        return hipErrorInvalidValue;
    }
    if device1 >= ctx::device_count() || device2 >= ctx::device_count() {
        return hipErrorInvalidDevice;
    }
    let mut can = 0;
    let r = unsafe { hipDeviceCanAccessPeer(&mut can, device1, device2) };
    if r != hipSuccess {
        return r;
    }
    if can == 0 {
        (*linktype, *hopcount) = (u32::MAX, 0);
        return hipSuccess;
    }
    let d = tri!(ctx::initialized());
    let mut atomics = 0;
    // CU_DEVICE_P2P_ATTRIBUTE_NATIVE_ATOMIC_SUPPORTED.
    cu!((d.cuDeviceGetP2PAttribute)(&mut atomics, 3, device1, device2));
    *linktype = if atomics != 0 { 4 } else { 2 };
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

/// Limits as CLR's `hipDeviceSetLimit`: the stack size (ROCm's, `stack::limit`: the private segment of kernels
/// with a dynamic stack), device malloc's initial heap (`hostcall::set_initial_heap`) and the scratch use-once
/// threshold (`scratch_limit`); any other is `hipErrorUnsupportedLimit` (the printf FIFO too: HIP's printf is a
/// hostcall).
pub fn hipDeviceSetLimit(limit: hipLimit_t, value: usize) -> hipError_t {
    if limit >= hipLimitRange {
        return hipErrorInvalidValue;
    }
    tri!(ctx::bind());
    let device = ctx::current();
    match limit {
        hipLimitStackSize => tri!(crate::stack::limit(value as u64)),
        hipLimitMallocHeapSize => tri!(crate::hostcall::set_initial_heap(device, value)),
        hipExtLimitScratchCurrent => {
            if value as u64 > scratch_max() {
                return hipErrorInvalidValue;
            }
            SCRATCH.lock().unwrap().retain(|(d, _)| *d != device);
            SCRATCH.lock().unwrap().push((device, value as u64));
        }
        _ => return hipErrorUnsupportedLimit,
    }
    hipSuccess
}

/// As CLR's `hipDeviceGetLimit`: the stack size, the initial malloc heap, and the scratch limits ROCr gives a
/// device of the profile's XCCs (4 GiB of scratch aperture each; a use-once threshold of 3 GiB each unless set).
pub fn hipDeviceGetLimit(pValue: Option<&mut usize>, limit: hipLimit_t) -> hipError_t {
    let Some(pValue) = pValue else { return hipErrorInvalidValue };
    if limit >= hipLimitRange {
        return hipErrorInvalidValue;
    }
    tri!(ctx::bind());
    let device = ctx::current();
    *pValue = match limit {
        hipLimitStackSize => crate::stack::get(device) as usize,
        hipLimitMallocHeapSize => crate::hostcall::initial_heap(device),
        hipExtLimitScratchMin => 0,
        hipExtLimitScratchMax => scratch_max() as usize,
        hipExtLimitScratchCurrent => scratch_current(device) as usize,
        _ => return hipErrorUnsupportedLimit,
    };
    hipSuccess
}

/// Scratch use-once thresholds set, by device.
static SCRATCH: std::sync::Mutex<Vec<(c_int, u64)>> = std::sync::Mutex::new(Vec::new());

fn xccs() -> u64 {
    ctx::profile().device.xccs.unwrap_or(1) as u64
}

/// ROCr's `MaxScratchDevice`: a 4 GiB scratch aperture per XCC.
fn scratch_max() -> u64 {
    xccs() << 32
}

/// ROCr's `scratch_limit_async_threshold_`: 3 GiB per XCC unless set.
fn scratch_current(device: c_int) -> u64 {
    SCRATCH.lock().unwrap().iter().find(|(d, _)| *d == device).map_or(3 * (xccs() << 30), |&(_, v)| v)
}

/// As CLR's: one of HIP's four cache configurations, which changes nothing (hip_runtime_api.h: AMD devices have no
/// reconfigurable cache), refused during a capture CLR refuses it in (`capture::refused`).
pub fn hipDeviceSetCacheConfig(cacheConfig: hipFuncCache_t) -> hipError_t {
    tri!(ctx::bind());
    if cacheConfig > hipFuncCachePreferEqual {
        return hipErrorInvalidValue;
    }
    tri!(super::capture::refused());
    hipSuccess
}

/// As CLR's: `hipFuncCachePreferNone`, whatever was set.
pub fn hipDeviceGetCacheConfig(cacheConfig: Option<&mut hipFuncCache_t>) -> hipError_t {
    let Some(cacheConfig) = cacheConfig else { return hipErrorInvalidValue };
    tri!(ctx::bind());
    *cacheConfig = hipFuncCachePreferNone;
    hipSuccess
}

/// As CLR's: one of HIP's three bank sizes, which changes nothing (banks are 4 bytes wide, as
/// `hipDeviceGetSharedMemConfig` says), refused during a capture CLR refuses it in (`capture::refused`).
pub fn hipDeviceSetSharedMemConfig(config: hipSharedMemConfig) -> hipError_t {
    tri!(ctx::bind());
    if config > hipSharedMemBankSizeEightByte {
        return hipErrorInvalidValue;
    }
    tri!(super::capture::refused());
    hipSuccess
}

pub fn hipDeviceGetSharedMemConfig(pConfig: Option<&mut hipSharedMemConfig>) -> hipError_t {
    let Some(pConfig) = pConfig else { return hipErrorInvalidValue };
    *pConfig = hipSharedMemBankSizeFourByte;
    hipSuccess
}

/// Scheduling flags have CUDA's bits; they set the current device's primary context flags.
/// Each device's scheduling flags as `hipGetDeviceFlags` reports them (CLR's `hip::Device::flags_`, spin-waiting
/// until set).
static DEVICE_FLAGS: [std::sync::atomic::AtomicU32; 64] =
    [const { std::sync::atomic::AtomicU32::new(hipDeviceScheduleSpin) }; 64];

/// Sets the flags `hipGetDeviceFlags` reports for `device` (CLR's `hip::Device::setFlags`).
pub(crate) fn set_device_flags(device: c_int, flags: c_uint) {
    DEVICE_FLAGS[device as usize % 64].store(flags, std::sync::atomic::Ordering::Relaxed);
}

/// As CLR's: one scheduling flag (or auto), besides only map-host and local-memory resize; the scheduling flag is
/// kept (and `hipGetDeviceFlags` reports it) and given to CUDA's primary context, whose flags have the same bits.
pub fn hipSetDeviceFlags(flags: c_uint) -> hipError_t {
    let d = tri!(ctx::initialized());
    if ctx::device_count() == 0 {
        return hipErrorNoDevice;
    }
    let schedule = flags & hipDeviceScheduleMask;
    let exclusive = hipDeviceScheduleSpin | hipDeviceScheduleYield | hipDeviceScheduleBlockingSync;
    if !matches!(
        schedule & exclusive,
        hipDeviceScheduleSpin | hipDeviceScheduleYield | hipDeviceScheduleBlockingSync | 0
    ) || flags & !(hipDeviceScheduleMask | hipDeviceMapHost | hipDeviceLmemResizeToMax) != 0
    {
        return hipErrorInvalidValue;
    }
    let device = ctx::current();
    // CUDA maps host memory by default and its local memory resize flag is deprecated.
    // SAFETY: device and schedule were checked above.
    unsafe { (d.cuDevicePrimaryCtxSetFlags_v2)(device, schedule) };
    DEVICE_FLAGS[device as usize % 64].store(schedule, std::sync::atomic::Ordering::Relaxed);
    hipSuccess
}

pub fn hipGetDeviceFlags(flags: Option<&mut c_uint>) -> hipError_t {
    let Some(flags) = flags else { return hipErrorInvalidValue };
    tri!(ctx::bind());
    *flags = DEVICE_FLAGS[ctx::current() as usize % 64].load(std::sync::atomic::Ordering::Relaxed);
    hipSuccess
}

/// The device closest to the wanted properties: the current one, as every device under zlocm runs kernels of one
/// architecture.
/// The properties `hipChooseDevice` compares, in CLR's order (`ihipChooseDevice`, hip_device_runtime.cpp): major,
/// minor, totalGlobalMem, sharedMemPerBlock, maxThreadsPerBlock, totalConstMem, multiProcessorCount,
/// maxThreadsPerMultiProcessor, memoryClockRate, memoryBusWidth, l2CacheSize, regsPerBlock,
/// maxSharedMemoryPerMultiProcessor, warpSize.
pub type Chosen = [i128; 14];

/// As CLR's `ihipChooseDevice`: among the devices with every property `want` gives (not 0) at least as large, the
/// first that matches the most of them; device 0 when none does. A device whose properties cannot be read is
/// compared as all 0, as CLR's zeroed properties are.
pub fn choose_device(want: &Chosen, props: impl Fn(c_int) -> Option<Chosen>) -> Result<c_int, hipError_t> {
    ctx::initialized()?;
    let (mut device, mut best) = (0, 0);
    for i in 0..ctx::device_count() {
        let have = props(i).unwrap_or([0; 14]);
        let asked = want.iter().filter(|&&w| w != 0).count();
        let matched = want.iter().zip(&have).filter(|&(&w, &h)| w != 0 && h >= w).count();
        if asked == matched {
            if matched > best {
                device = i;
            }
            best = best.max(matched);
        }
    }
    Ok(device)
}

/// The properties of `p` `hipChooseDevice` compares.
pub fn chosen(p: &hipDeviceProp_tR0600) -> Chosen {
    [
        p.major as i128,
        p.minor as i128,
        p.totalGlobalMem as i128,
        p.sharedMemPerBlock as i128,
        p.maxThreadsPerBlock as i128,
        p.totalConstMem as i128,
        p.multiProcessorCount as i128,
        p.maxThreadsPerMultiProcessor as i128,
        p.memoryClockRate as i128,
        p.memoryBusWidth as i128,
        p.l2CacheSize as i128,
        p.regsPerBlock as i128,
        p.maxSharedMemoryPerMultiProcessor as i128,
        p.warpSize as i128,
    ]
}

pub unsafe fn hipChooseDeviceR0600(device: Option<&mut c_int>, prop: *const hipDeviceProp_tR0600) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    if prop.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: the caller's properties.
    let want = chosen(unsafe { &*prop });
    *device = tri!(choose_device(&want, |i| {
        let mut p: hipDeviceProp_tR0600 = unsafe { std::mem::zeroed() };
        (hipGetDevicePropertiesR0600(Some(&mut p), i) == hipSuccess).then(|| chosen(&p))
    }));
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

/// The device's graph memory pool is zlocm's, as CLR's (`imp::graphmem`).
pub unsafe fn hipDeviceGetGraphMemAttribute(
    device: c_int,
    a: hipGraphMemAttributeType,
    value: *mut std::ffi::c_void,
) -> hipError_t {
    unsafe { super::graphmem::get_attribute(device, a, value) }
}

pub unsafe fn hipDeviceSetGraphMemAttribute(
    device: c_int,
    a: hipGraphMemAttributeType,
    value: *mut std::ffi::c_void,
) -> hipError_t {
    unsafe { super::graphmem::set_attribute(device, a, value) }
}

pub fn hipDeviceGraphMemTrim(device: c_int) -> hipError_t {
    super::graphmem::trim(device)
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
    // As CLR's: "hipErrorUnknown" stored for a code it does not know.
    match super::errors::error_name(hipError) {
        Some(n) => {
            *errorString = n.as_ptr();
            hipSuccess
        }
        None => {
            *errorString = c"hipErrorUnknown".as_ptr();
            hipErrorInvalidValue
        }
    }
}

/// As CLR's: the description, and `hipErrorInvalidValue` for a code it does not know (after storing "unknown
/// error").
pub unsafe fn hipDrvGetErrorString(hipError: hipError_t, errorString: Option<&mut *const c_char>) -> hipError_t {
    let Some(errorString) = errorString else { return hipErrorInvalidValue };
    let s = super::errors::error_string(hipError);
    *errorString = s.as_ptr();
    if hipError == hipErrorUnknown || s != c"unknown error" { hipSuccess } else { hipErrorInvalidValue }
}
