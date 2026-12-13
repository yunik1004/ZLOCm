//! Agents, regions and memory pools, caches, ISAs and wavefronts: their information and iteration, as ROCr's
//! `GpuAgent::GetInfo`, `CpuAgent::GetInfo`, `MemoryRegion::GetInfo` / `GetPoolInfo` / `GetAgentPoolInfo`,
//! `Cache::GetInfo` and `Isa::GetInfo` give them.

use crate::isa::{Isa, Wavefront};
use crate::runtime::{Agent, Cache, Grain, Kind, Pool, agent, bad_ptr, is_open, topology};
use std::ffi::{c_char, c_void};
use zlocm_hsa_sys::*;

const PAGE: usize = 4096;
/// The block size of ROCr's fragment allocator for VRAM (`HSA_AMD_MEMORY_POOL_INFO_RUNTIME_ALLOC_REC_GRANULE`).
const FRAGMENT_BLOCK: usize = 2 << 20;
/// The GPU's wall clock (`s_memrealtime`, which zlocm runs at 100 MHz as gfx9 has it).
pub const GPU_WALLCLOCK_HZ: u64 = 100_000_000;
/// `HSA_PUBLIC_NAME_SIZE`.
const NAME_SIZE: usize = 64;

// ROCr 7.14 agent queries added since the baseline bindings.
const KERNEL_WG_MAX_SIZE: hsa_agent_info_t = 0xA11D;
const KERNEL_CLUSTER_MAX_DIM: hsa_agent_info_t = 0xA11E;
const KERNEL_CLUSTER_MAX_SIZE: hsa_agent_info_t = 0xA11F;
const CLUSTER_MAX_DIM: hsa_agent_info_t = 0xA120;
const CLUSTER_MAX_SIZE: hsa_agent_info_t = 0xA121;
const KERNEL_WG_MAX_DIM: hsa_agent_info_t = 0xA122;
const MAX_DATA_PREFETCH_REGIONS: hsa_agent_info_t = 0xA123;
const GRID_MAX_DIM: [u64; 3] = [i32::MAX as u64, u16::MAX as u64, u16::MAX as u64];

/// Calls `f` on each item until it returns something other than `HSA_STATUS_SUCCESS`, which is returned.
fn each<T: Copy>(items: impl IntoIterator<Item = T>, mut f: impl FnMut(T) -> hsa_status_t) -> hsa_status_t {
    for i in items {
        let s = f(i);
        if s != HSA_STATUS_SUCCESS {
            return s;
        }
    }
    HSA_STATUS_SUCCESS
}

/// Writes a name into a buffer of `NAME_SIZE` bytes, NUL-padded.
unsafe fn put_name(value: *mut c_void, name: &str) {
    // SAFETY: the caller's buffer of the attribute's size.
    let b = unsafe { std::slice::from_raw_parts_mut(value.cast::<u8>(), NAME_SIZE) };
    b.fill(0);
    let n = name.len().min(NAME_SIZE - 1);
    b[..n].copy_from_slice(&name.as_bytes()[..n]);
}

pub unsafe fn hsa_iterate_agents(
    callback: Option<unsafe extern "C" fn(agent: hsa_agent_t, data: *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let Ok(t) = topology() else { return HSA_STATUS_ERROR_OUT_OF_RESOURCES };
    // SAFETY: the program's callback with its data.
    each(t.agents.iter().copied(), |a| unsafe { callback(a.handle(), data) })
}

pub unsafe fn hsa_agent_get_info(agent: hsa_agent_t, attribute: hsa_agent_info_t, value: *mut c_void) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let a = agent!(agent);
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match a.kind {
            Kind::Cpu => cpu_info(a, attribute, value),
            Kind::Gpu(_) => gpu_info(a, attribute, value),
        }
    }
}

unsafe fn cpu_info(a: &'static Agent, attribute: hsa_agent_info_t, value: *mut c_void) -> hsa_status_t {
    let t = topology().expect("an open runtime has its topology");
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        let u32v = value.cast::<u32>();
        match attribute {
            HSA_AGENT_INFO_NAME | HSA_AMD_AGENT_INFO_PRODUCT_NAME => put_name(value, &a.cpu.name),
            HSA_AGENT_INFO_VENDOR_NAME => put_name(value, "CPU"),
            HSA_AGENT_INFO_FEATURE => *u32v = 0,
            HSA_AGENT_INFO_MACHINE_MODEL => *u32v = HSA_MACHINE_MODEL_LARGE,
            HSA_AGENT_INFO_BASE_PROFILE_DEFAULT_FLOAT_ROUNDING_MODES | HSA_AGENT_INFO_DEFAULT_FLOAT_ROUNDING_MODE => {
                *u32v = HSA_DEFAULT_FLOAT_ROUNDING_MODE_NEAR
            }
            HSA_AGENT_INFO_FAST_F16_OPERATION => *value.cast::<bool>() = false,
            HSA_AGENT_INFO_PROFILE => *u32v = HSA_PROFILE_FULL,
            HSA_AGENT_INFO_WAVEFRONT_SIZE
            | HSA_AGENT_INFO_WORKGROUP_MAX_SIZE
            | HSA_AGENT_INFO_GRID_MAX_SIZE
            | HSA_AGENT_INFO_FBARRIER_MAX_SIZE
            | HSA_AGENT_INFO_QUEUES_MAX
            | HSA_AGENT_INFO_QUEUE_MIN_SIZE
            | HSA_AGENT_INFO_QUEUE_MAX_SIZE => *u32v = 0,
            HSA_AGENT_INFO_WORKGROUP_MAX_DIM => *value.cast::<[u16; 3]>() = [0; 3],
            HSA_AGENT_INFO_GRID_MAX_DIM => *value.cast::<hsa_dim3_t>() = hsa_dim3_t::default(),
            HSA_AGENT_INFO_QUEUE_TYPE => *u32v = HSA_QUEUE_TYPE_MULTI,
            HSA_AGENT_INFO_NODE | HSA_AMD_AGENT_INFO_DRIVER_NODE_ID => *u32v = a.node,
            HSA_AGENT_INFO_DEVICE => *u32v = HSA_DEVICE_TYPE_CPU,
            HSA_AGENT_INFO_CACHE_SIZE => {
                let c = &mut *value.cast::<[u32; 4]>();
                *c = [0; 4];
                for cache in &a.caches {
                    c[cache.level as usize - 1] = cache.size;
                }
            }
            HSA_AGENT_INFO_ISA => (*value.cast::<hsa_isa_t>()).handle = 0,
            HSA_AGENT_INFO_EXTENSIONS => std::ptr::write_bytes(value.cast::<u8>(), 0, 128),
            HSA_AGENT_INFO_VERSION_MAJOR | HSA_AGENT_INFO_VERSION_MINOR => *value.cast::<u16>() = 1,
            HSA_EXT_AGENT_INFO_IMAGE_1D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_1DA_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_1DB_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_ARRAY_MAX_LAYERS
            | HSA_EXT_AGENT_INFO_MAX_IMAGE_RD_HANDLES
            | HSA_EXT_AGENT_INFO_MAX_IMAGE_RORW_HANDLES
            | HSA_EXT_AGENT_INFO_MAX_SAMPLER_HANDLERS => *u32v = 0,
            HSA_EXT_AGENT_INFO_IMAGE_2D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DA_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DDEPTH_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DADEPTH_MAX_ELEMENTS => *value.cast::<[u32; 2]>() = [0; 2],
            HSA_EXT_AGENT_INFO_IMAGE_3D_MAX_ELEMENTS => *value.cast::<[u32; 3]>() = [0; 3],
            HSA_AMD_AGENT_INFO_CHIP_ID => *u32v = 0,
            HSA_AMD_AGENT_INFO_CACHELINE_SIZE => *u32v = 64,
            HSA_AMD_AGENT_INFO_COMPUTE_UNIT_COUNT => *u32v = a.cpu.cores,
            HSA_AMD_AGENT_INFO_MAX_CLOCK_FREQUENCY => *u32v = a.cpu.max_clock_mhz,
            HSA_AMD_AGENT_INFO_MAX_ADDRESS_WATCH_POINTS => *u32v = 1,
            HSA_AMD_AGENT_INFO_BDFID
            | HSA_AMD_AGENT_INFO_MAX_WAVES_PER_CU
            | HSA_AMD_AGENT_INFO_NUM_SIMDS_PER_CU
            | HSA_AMD_AGENT_INFO_NUM_SHADER_ENGINES
            | HSA_AMD_AGENT_INFO_NUM_SHADER_ARRAYS_PER_SE
            | HSA_AMD_AGENT_INFO_DOMAIN
            | HSA_AMD_AGENT_INFO_ASIC_REVISION
            | HSA_AMD_AGENT_INFO_ASIC_FAMILY_ID
            | HSA_AMD_AGENT_INFO_UCODE_VERSION
            | HSA_AMD_AGENT_INFO_SDMA_UCODE_VERSION
            | HSA_AMD_AGENT_INFO_NUM_SDMA_ENG
            | HSA_AMD_AGENT_INFO_NUM_SDMA_XGMI_ENG
            | HSA_AMD_AGENT_INFO_NUM_XCC
            | HSA_AMD_AGENT_INFO_DRIVER_UID => *u32v = 0,
            HSA_AMD_AGENT_INFO_HDP_FLUSH => *value.cast::<hsa_amd_hdp_flush_t>() = hsa_amd_hdp_flush_t::default(),
            HSA_AMD_AGENT_INFO_UUID => std::ptr::copy_nonoverlapping(c"CPU-XX".as_ptr(), value.cast(), 7),
            HSA_AMD_AGENT_INFO_SVM_DIRECT_HOST_ACCESS => *value.cast::<bool>() = true,
            HSA_AMD_AGENT_INFO_TIMESTAMP_FREQUENCY => *value.cast::<u64>() = crate::system::system_clock_frequency(),
            HSA_AMD_AGENT_INFO_IOMMU_SUPPORT => *u32v = HSA_IOMMU_SUPPORT_NONE,
            HSA_AMD_AGENT_INFO_NEAREST_CPU => (*value.cast::<hsa_agent_t>()).handle = 0,
            HSA_AMD_AGENT_INFO_MEMORY_PROPERTIES | HSA_AMD_AGENT_INFO_AQL_EXTENSIONS => {
                std::ptr::write_bytes(value.cast::<u8>(), 0, 8)
            }
            MAX_DATA_PREFETCH_REGIONS => *u32v = 0,
            HSA_AMD_AGENT_INFO_SCRATCH_LIMIT_MAX | HSA_AMD_AGENT_INFO_SCRATCH_LIMIT_CURRENT => *value.cast::<u64>() = 0,
            HSA_AMD_AGENT_INFO_CLOCK_COUNTERS => {
                *value.cast::<hsa_amd_clock_counters_t>() = hsa_amd_clock_counters_t::default()
            }
            _ => {
                let _ = t;
                return HSA_STATUS_ERROR_INVALID_ARGUMENT;
            }
        }
    }
    HSA_STATUS_SUCCESS
}

unsafe fn gpu_info(a: &'static Agent, attribute: hsa_agent_info_t, value: *mut c_void) -> hsa_status_t {
    let g = &a.gpu;
    let isa = a.isa.expect("a GPU agent has an ISA");
    // ROCr reports no image support for gfx9.4 and gfx9.5; zlocm's HIP has no texture path for any device.
    let images = false;
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        let u32v = value.cast::<u32>();
        match attribute {
            HSA_AGENT_INFO_NAME => put_name(value, isa.processor()),
            HSA_AGENT_INFO_VENDOR_NAME => put_name(value, "AMD"),
            HSA_AGENT_INFO_FEATURE => *u32v = HSA_AGENT_FEATURE_KERNEL_DISPATCH,
            HSA_AGENT_INFO_MACHINE_MODEL => *u32v = HSA_MACHINE_MODEL_LARGE,
            HSA_AGENT_INFO_BASE_PROFILE_DEFAULT_FLOAT_ROUNDING_MODES | HSA_AGENT_INFO_DEFAULT_FLOAT_ROUNDING_MODE => {
                *u32v = HSA_DEFAULT_FLOAT_ROUNDING_MODE_NEAR
            }
            HSA_AGENT_INFO_FAST_F16_OPERATION => *value.cast::<bool>() = isa.version.0 >= 8,
            HSA_AGENT_INFO_PROFILE => *u32v = if g.integrated { HSA_PROFILE_FULL } else { HSA_PROFILE_BASE },
            HSA_AGENT_INFO_WAVEFRONT_SIZE => *u32v = g.wave,
            HSA_AGENT_INFO_WORKGROUP_MAX_DIM => *value.cast::<[u16; 3]>() = [1024; 3],
            HSA_AGENT_INFO_WORKGROUP_MAX_SIZE => *u32v = 1024,
            HSA_AGENT_INFO_GRID_MAX_DIM => {
                let [x, y, z] = GRID_MAX_DIM.map(|n| n as u32);
                *value.cast::<hsa_dim3_t>() = hsa_dim3_t { x, y, z }
            }
            HSA_AGENT_INFO_GRID_MAX_SIZE => *u32v = u32::MAX,
            HSA_AGENT_INFO_FBARRIER_MAX_SIZE => *u32v = 32,
            HSA_AGENT_INFO_QUEUES_MAX => *u32v = 128,
            HSA_AGENT_INFO_QUEUE_MIN_SIZE => *u32v = crate::queue::MIN_SIZE,
            HSA_AGENT_INFO_QUEUE_MAX_SIZE => *u32v = crate::queue::MAX_SIZE,
            HSA_AGENT_INFO_QUEUE_TYPE => *u32v = HSA_QUEUE_TYPE_MULTI,
            HSA_AGENT_INFO_NODE | HSA_AMD_AGENT_INFO_DRIVER_NODE_ID => *u32v = a.node,
            HSA_AGENT_INFO_DEVICE => *u32v = HSA_DEVICE_TYPE_GPU,
            HSA_AGENT_INFO_CACHE_SIZE => {
                let c = &mut *value.cast::<[u32; 4]>();
                *c = [0; 4];
                for cache in &a.caches {
                    c[cache.level as usize - 1] += cache.size;
                }
            }
            HSA_AGENT_INFO_ISA => (*value.cast::<hsa_isa_t>()).handle = isa as *const Isa as u64,
            HSA_AGENT_INFO_EXTENSIONS => crate::system::extension_bits(value, crate::pc_sampling::available()),
            HSA_AGENT_INFO_VERSION_MAJOR | HSA_AGENT_INFO_VERSION_MINOR => *value.cast::<u16>() = 1,
            HSA_EXT_AGENT_INFO_IMAGE_1D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_1DA_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_1DB_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DA_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DDEPTH_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DADEPTH_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_3D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_ARRAY_MAX_LAYERS => {
                return crate::ext::hsa_amd_image_get_info_max_dim(a.handle(), attribute, value);
            }
            HSA_EXT_AGENT_INFO_MAX_IMAGE_RD_HANDLES => *u32v = if images { 128 } else { 0 },
            HSA_EXT_AGENT_INFO_MAX_IMAGE_RORW_HANDLES => *u32v = if images { 64 } else { 0 },
            HSA_EXT_AGENT_INFO_MAX_SAMPLER_HANDLERS => *u32v = if images { 16 } else { 0 },
            HSA_AMD_AGENT_INFO_CHIP_ID => *u32v = g.chip_id,
            HSA_AMD_AGENT_INFO_CACHELINE_SIZE => *u32v = 128,
            HSA_AMD_AGENT_INFO_COMPUTE_UNIT_COUNT => *u32v = g.compute_units,
            HSA_AMD_AGENT_INFO_COOPERATIVE_COMPUTE_UNIT_COUNT => *u32v = g.cooperative_cus,
            HSA_AMD_AGENT_INFO_MAX_CLOCK_FREQUENCY => *u32v = g.max_clock_mhz,
            HSA_AMD_AGENT_INFO_MAX_ADDRESS_WATCH_POINTS => *u32v = 1,
            HSA_AMD_AGENT_INFO_BDFID => *u32v = g.bdf,
            HSA_AMD_AGENT_INFO_MEMORY_WIDTH => *u32v = g.memory_width,
            HSA_AMD_AGENT_INFO_MEMORY_MAX_FREQUENCY => *u32v = g.memory_clock_mhz,
            HSA_AMD_AGENT_INFO_PRODUCT_NAME => put_name(value, &g.product),
            HSA_AMD_AGENT_INFO_MAX_WAVES_PER_CU => *u32v = g.threads_per_cu / g.wave.max(1),
            HSA_AMD_AGENT_INFO_NUM_SIMDS_PER_CU => *u32v = 4,
            HSA_AMD_AGENT_INFO_NUM_SHADER_ENGINES => *u32v = g.xccs,
            HSA_AMD_AGENT_INFO_NUM_SHADER_ARRAYS_PER_SE => *u32v = 1,
            HSA_AMD_AGENT_INFO_HDP_FLUSH => *value.cast::<hsa_amd_hdp_flush_t>() = hsa_amd_hdp_flush_t::default(),
            HSA_AMD_AGENT_INFO_DOMAIN => *u32v = g.pci_domain,
            HSA_AMD_AGENT_INFO_COOPERATIVE_QUEUES => *value.cast::<bool>() = g.cooperative,
            HSA_AMD_AGENT_INFO_UUID => {
                let s = if g.uuid == 0 { "GPU-XX\0".to_string() } else { format!("GPU-{:016x}\0", g.uuid) };
                std::ptr::copy_nonoverlapping(s.as_ptr(), value.cast::<u8>(), s.len());
            }
            HSA_AMD_AGENT_INFO_ASIC_REVISION => *u32v = 0,
            HSA_AMD_AGENT_INFO_SVM_DIRECT_HOST_ACCESS => *value.cast::<bool>() = g.integrated,
            HSA_AMD_AGENT_INFO_MEMORY_AVAIL => {
                let free = crate::hip::on_device(a.device().unwrap_or(0), |h| {
                    let (mut free, mut total) = (0, 0);
                    (h.hipMemGetInfo)(&mut free, &mut total);
                    free
                });
                match free {
                    Ok(f) => *value.cast::<u64>() = f as u64,
                    Err(_) => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
                }
            }
            HSA_AMD_AGENT_INFO_TIMESTAMP_FREQUENCY => *value.cast::<u64>() = GPU_WALLCLOCK_HZ,
            HSA_AMD_AGENT_INFO_ASIC_FAMILY_ID => *u32v = 0,
            HSA_AMD_AGENT_INFO_UCODE_VERSION | HSA_AMD_AGENT_INFO_SDMA_UCODE_VERSION => *u32v = 0,
            HSA_AMD_AGENT_INFO_NUM_SDMA_ENG | HSA_AMD_AGENT_INFO_NUM_SDMA_XGMI_ENG => *u32v = 0,
            HSA_AMD_AGENT_INFO_IOMMU_SUPPORT => *u32v = HSA_IOMMU_SUPPORT_NONE,
            HSA_AMD_AGENT_INFO_NUM_XCC => *u32v = g.xccs,
            HSA_AMD_AGENT_INFO_DRIVER_UID => *u32v = a.node,
            HSA_AMD_AGENT_INFO_NEAREST_CPU => {
                *value.cast::<hsa_agent_t>() = topology().map(|t| t.cpu().handle()).unwrap_or_default()
            }
            HSA_AMD_AGENT_INFO_MEMORY_PROPERTIES => {
                let b = &mut *value.cast::<[u8; 8]>();
                *b = [0; 8];
                if g.integrated {
                    b[HSA_AMD_MEMORY_PROPERTY_AGENT_IS_APU as usize / 8] |=
                        1 << (HSA_AMD_MEMORY_PROPERTY_AGENT_IS_APU % 8);
                }
            }
            HSA_AMD_AGENT_INFO_AQL_EXTENSIONS => {
                // ROCr's GetAqlInfoProperties sets bit HSA_AMD_AQL_PROPERTY_EXT_DISPATCH (1).
                let mut flags = [0u8; 8];
                if a.cluster_workgroups() > 1 {
                    flags[0] = 1 << 1;
                }
                *value.cast::<[u8; 8]>() = flags;
            }
            KERNEL_WG_MAX_DIM | KERNEL_CLUSTER_MAX_DIM => *value.cast::<[u64; 3]>() = GRID_MAX_DIM,
            KERNEL_WG_MAX_SIZE | KERNEL_CLUSTER_MAX_SIZE => *value.cast::<u64>() = GRID_MAX_DIM.into_iter().product(),
            CLUSTER_MAX_DIM => *value.cast::<[u64; 3]>() = [u64::from(a.cluster_workgroups()); 3],
            CLUSTER_MAX_SIZE => *value.cast::<u64>() = u64::from(a.cluster_workgroups()),
            MAX_DATA_PREFETCH_REGIONS => {
                *u32v = a
                    .device()
                    .and_then(|device| crate::hip::hip().ok().map(|h| h.prefetch_regions(device)))
                    .unwrap_or(0)
            }
            HSA_AMD_AGENT_INFO_SCRATCH_LIMIT_MAX | HSA_AMD_AGENT_INFO_SCRATCH_LIMIT_CURRENT => {
                *value.cast::<u64>() = crate::queue::scratch_limit(a)
            }
            HSA_AMD_AGENT_INFO_CLOCK_COUNTERS => {
                let now = crate::system::system_clock();
                *value.cast::<hsa_amd_clock_counters_t>() = hsa_amd_clock_counters_t {
                    gpu_clock_counter: now / (1_000_000_000 / GPU_WALLCLOCK_HZ),
                    cpu_clock_counter: now,
                    system_clock_counter: now,
                    system_clock_frequency: crate::system::system_clock_frequency(),
                };
            }
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_agent_get_exception_policies(
    agent: hsa_agent_t,
    profile: hsa_profile_t,
    mask: *mut u16,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(mask);
    if profile != HSA_PROFILE_BASE && profile != HSA_PROFILE_FULL {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = agent!(agent);
    // SAFETY: checked not null.
    unsafe { *mask = 0 };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_agent_iterate_caches(
    agent: hsa_agent_t,
    callback: Option<unsafe extern "C" fn(cache: hsa_cache_t, data: *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let a = agent!(agent);
    // SAFETY: the program's callback with its data.
    each(a.caches.iter(), |c| unsafe { callback(hsa_cache_t { handle: c as *const Cache as u64 }, data) })
}

/// The cache of a handle, if it is one.
fn cache_of(cache: hsa_cache_t) -> Option<&'static Cache> {
    topology().ok()?.agents.iter().flat_map(|a| a.caches.iter()).find(|c| *c as *const Cache as u64 == cache.handle)
}

pub unsafe fn hsa_cache_get_info(cache: hsa_cache_t, attribute: hsa_cache_info_t, value: *mut c_void) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let Some(c) = cache_of(cache) else { return HSA_STATUS_ERROR_INVALID_CACHE };
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_CACHE_INFO_NAME_LENGTH => *value.cast::<u32>() = (c.name.len() - 1) as u32,
            // ROCr writes a pointer to its name.
            HSA_CACHE_INFO_NAME => *value.cast::<*const c_char>() = c.name.as_ptr().cast(),
            HSA_CACHE_INFO_LEVEL => *value.cast::<u8>() = c.level,
            HSA_CACHE_INFO_SIZE => *value.cast::<u32>() = c.size,
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

/// The memory pools of an agent (`VisitRegion`): its own, and for a GPU the CPU's system pools too, which ROCr
/// lists for regions (`hsa_agent_iterate_regions`) but not for memory pools.
pub unsafe fn hsa_agent_iterate_regions(
    agent: hsa_agent_t,
    callback: Option<unsafe extern "C" fn(region: hsa_region_t, data: *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let a = agent!(agent);
    let t = topology().expect("an open runtime has its topology");
    let mut regions: Vec<&'static Pool> = a.pools().to_vec();
    if a.kind != Kind::Cpu {
        regions.extend(t.cpu().pools().iter().copied());
    }
    // SAFETY: the program's callback with its data.
    each(regions, |p| unsafe { callback(hsa_region_t { handle: p.handle() }, data) })
}

pub unsafe fn hsa_amd_agent_iterate_memory_pools(
    agent: hsa_agent_t,
    callback: Option<unsafe extern "C" fn(memory_pool: hsa_amd_memory_pool_t, data: *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let a = agent!(agent);
    // SAFETY: the program's callback with its data.
    each(a.pools().iter().copied(), |p| unsafe { callback(hsa_amd_memory_pool_t { handle: p.handle() }, data) })
}

/// `MemoryRegion::GetInfo` of a pool.
unsafe fn region_info(p: &'static Pool, attribute: u32, value: *mut c_void) -> hsa_status_t {
    let global = p.grain != Grain::Group;
    let page_aligned = (p.size as usize) & !(PAGE - 1);
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_REGION_INFO_SEGMENT => {
                *value.cast::<u32>() = if global { HSA_REGION_SEGMENT_GLOBAL } else { HSA_REGION_SEGMENT_GROUP }
            }
            HSA_REGION_INFO_GLOBAL_FLAGS => {
                *value.cast::<u32>() = if !global {
                    0
                } else {
                    let base = match p.grain {
                        Grain::Fine | Grain::Kernarg => HSA_REGION_GLOBAL_FLAG_FINE_GRAINED,
                        Grain::ExtendedFine => HSA_REGION_GLOBAL_FLAG_EXTENDED_SCOPE_FINE_GRAINED,
                        _ => HSA_REGION_GLOBAL_FLAG_COARSE_GRAINED,
                    };
                    base | if p.grain == Grain::Kernarg { HSA_REGION_GLOBAL_FLAG_KERNARG } else { 0 }
                }
            }
            HSA_REGION_INFO_SIZE => *value.cast::<usize>() = p.size as usize,
            // The system's fine grained pool is the system memory ROCr counts for system allocations.
            HSA_REGION_INFO_ALLOC_MAX_SIZE => *value.cast::<usize>() = if global { page_aligned } else { 0 },
            HSA_REGION_INFO_RUNTIME_ALLOC_ALLOWED => *value.cast::<bool>() = global,
            HSA_REGION_INFO_RUNTIME_ALLOC_GRANULE | HSA_REGION_INFO_RUNTIME_ALLOC_ALIGNMENT => {
                *value.cast::<usize>() = if global { PAGE } else { 0 }
            }
            HSA_AMD_REGION_INFO_HOST_ACCESSIBLE => *value.cast::<bool>() = p.system(),
            HSA_AMD_REGION_INFO_BASE => *value.cast::<*mut c_void>() = std::ptr::null_mut(),
            HSA_AMD_REGION_INFO_BUS_WIDTH => {
                *value.cast::<u32>() = if p.local() { p.owner.gpu.memory_width } else { 0 }
            }
            HSA_AMD_REGION_INFO_MAX_CLOCK_FREQUENCY => {
                *value.cast::<u32>() = if p.local() { p.owner.gpu.memory_clock_mhz } else { 0 }
            }
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_region_get_info(
    region: hsa_region_t,
    attribute: hsa_region_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let Some(p) = Pool::of(region.handle) else { return HSA_STATUS_ERROR_INVALID_REGION };
    // SAFETY: the caller's value.
    unsafe { region_info(p, attribute, value) }
}

pub unsafe fn hsa_amd_memory_pool_get_info(
    memory_pool: hsa_amd_memory_pool_t,
    attribute: hsa_amd_memory_pool_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let Some(p) = Pool::of(memory_pool.handle) else { return HSA_STATUS_ERROR_INVALID_MEMORY_POOL };
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_AMD_MEMORY_POOL_INFO_SEGMENT
            | HSA_AMD_MEMORY_POOL_INFO_GLOBAL_FLAGS
            | HSA_AMD_MEMORY_POOL_INFO_SIZE
            | HSA_AMD_MEMORY_POOL_INFO_RUNTIME_ALLOC_ALLOWED
            | HSA_AMD_MEMORY_POOL_INFO_RUNTIME_ALLOC_GRANULE
            | HSA_AMD_MEMORY_POOL_INFO_RUNTIME_ALLOC_ALIGNMENT => return region_info(p, attribute, value),
            HSA_AMD_MEMORY_POOL_INFO_ALLOC_MAX_SIZE => return region_info(p, HSA_REGION_INFO_ALLOC_MAX_SIZE, value),
            HSA_AMD_MEMORY_POOL_INFO_ACCESSIBLE_BY_ALL => *value.cast::<bool>() = p.system(),
            HSA_AMD_MEMORY_POOL_INFO_LOCATION => {
                *value.cast::<u32>() = if p.local() {
                    HSA_AMD_MEMORY_POOL_LOCATION_GPU
                } else if p.system() {
                    HSA_AMD_MEMORY_POOL_LOCATION_CPU
                } else {
                    return HSA_STATUS_ERROR_INVALID_ARGUMENT;
                }
            }
            HSA_AMD_MEMORY_POOL_INFO_RUNTIME_ALLOC_REC_GRANULE => {
                *value.cast::<usize>() = if p.system() {
                    PAGE
                } else if p.local() {
                    FRAGMENT_BLOCK
                } else {
                    0
                }
            }
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

/// The number of hops between two agents (`Runtime::GetLinkInfo`): none to itself, one between the CPU and a GPU
/// (PCIe), one between GPUs that can reach each other's memory, none (no link) otherwise.
pub fn hops(from: &'static Agent, to: &'static Agent) -> u32 {
    if std::ptr::eq(from, to) {
        return 0;
    }
    match (from.device(), to.device()) {
        (Some(a), Some(b)) => {
            let can = crate::hip::hip()
                .map(|h| {
                    let mut c = 0;
                    // SAFETY: a valid out-pointer.
                    unsafe { (h.hipDeviceCanAccessPeer)(&mut c, a, b) };
                    c != 0
                })
                .unwrap_or(false);
            u32::from(can)
        }
        _ => 1,
    }
}

/// `MemoryRegion::GetAccessInfo`: how an agent may reach a pool.
pub fn access(agent: &'static Agent, p: &'static Pool) -> hsa_amd_memory_pool_access_t {
    if std::ptr::eq(agent, p.owner) {
        return HSA_AMD_MEMORY_POOL_ACCESS_ALLOWED_BY_DEFAULT;
    }
    if hops(agent, p.owner) < 1 {
        return HSA_AMD_MEMORY_POOL_ACCESS_NEVER_ALLOWED;
    }
    if p.system() {
        return if agent.kind == Kind::Cpu {
            HSA_AMD_MEMORY_POOL_ACCESS_ALLOWED_BY_DEFAULT
        } else {
            HSA_AMD_MEMORY_POOL_ACCESS_DISALLOWED_BY_DEFAULT
        };
    }
    if p.local() {
        // Coarse and extended fine grained VRAM, whatever the link.
        return HSA_AMD_MEMORY_POOL_ACCESS_DISALLOWED_BY_DEFAULT;
    }
    HSA_AMD_MEMORY_POOL_ACCESS_NEVER_ALLOWED
}

pub unsafe fn hsa_amd_agent_memory_pool_get_info(
    agent: hsa_agent_t,
    memory_pool: hsa_amd_memory_pool_t,
    attribute: hsa_amd_agent_memory_pool_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let a = agent!(agent);
    let Some(p) = Pool::of(memory_pool.handle) else { return HSA_STATUS_ERROR_INVALID_MEMORY_POOL };
    let access = access(a, p);
    let hops = if access != HSA_AMD_MEMORY_POOL_ACCESS_NEVER_ALLOWED { hops(a, p.owner) } else { 0 };
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_AMD_AGENT_MEMORY_POOL_INFO_ACCESS => *value.cast::<u32>() = access,
            HSA_AMD_AGENT_MEMORY_POOL_INFO_NUM_LINK_HOPS => *value.cast::<u32>() = hops,
            HSA_AMD_AGENT_MEMORY_POOL_INFO_LINK_INFO => {
                let mut l = hsa_amd_memory_pool_link_info_t::default();
                if hops > 0 {
                    l.atomic_support_32bit = true;
                    l.atomic_support_64bit = true;
                    l.link_type = HSA_AMD_LINK_INFO_TYPE_PCIE;
                    l.numa_distance = 20;
                }
                *value.cast::<hsa_amd_memory_pool_link_info_t>() = l;
            }
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

/// The ISA of a handle, if it is one of the registry's or an agent's.
pub fn isa_of(isa: hsa_isa_t) -> Option<&'static Isa> {
    crate::isa::registry().values().copied().find(|i| *i as *const Isa as u64 == isa.handle).or_else(|| {
        topology().ok()?.agents.iter().filter_map(|a| a.isa).find(|i| *i as *const Isa as u64 == isa.handle)
    })
}

macro_rules! isa {
    ($i:expr) => {
        match isa_of($i) {
            Some(i) => i,
            None => return HSA_STATUS_ERROR_INVALID_ISA,
        }
    };
}

pub unsafe fn hsa_isa_from_name(name: *const c_char, isa: *mut hsa_isa_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(name, isa);
    // SAFETY: a C string.
    let name = unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy();
    match crate::isa::by_name(&name) {
        Some(i) => {
            // SAFETY: checked not null.
            unsafe { (*isa).handle = i as *const Isa as u64 };
            HSA_STATUS_SUCCESS
        }
        None => HSA_STATUS_ERROR_INVALID_ISA_NAME,
    }
}

pub unsafe fn hsa_agent_iterate_isas(
    agent: hsa_agent_t,
    callback: Option<unsafe extern "C" fn(isa: hsa_isa_t, data: *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let a = agent!(agent);
    // SAFETY: the program's callback with its data.
    each(a.isa, |i| unsafe { callback(hsa_isa_t { handle: i as *const Isa as u64 }, data) })
}

/// `Isa::GetInfo`; `false` for an attribute it does not answer.
unsafe fn isa_info(i: &Isa, attribute: hsa_isa_info_t, value: *mut c_void) -> bool {
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_ISA_INFO_NAME_LENGTH => *value.cast::<u32>() = i.name().len() as u32 + 1,
            HSA_ISA_INFO_NAME => {
                let n = i.name();
                std::ptr::copy_nonoverlapping(n.as_ptr(), value.cast::<u8>(), n.len());
                *value.cast::<u8>().add(n.len()) = 0;
            }
            HSA_ISA_INFO_CALL_CONVENTION_COUNT => *value.cast::<u32>() = 1,
            HSA_ISA_INFO_CALL_CONVENTION_INFO_WAVEFRONT_SIZE => *value.cast::<u32>() = 64,
            HSA_ISA_INFO_CALL_CONVENTION_INFO_WAVEFRONTS_PER_COMPUTE_UNIT => *value.cast::<u32>() = 40,
            HSA_ISA_INFO_MACHINE_MODELS => *value.cast::<[bool; 2]>() = [false, true],
            HSA_ISA_INFO_PROFILES => {
                *value.cast::<[bool; 2]>() = [true, i.version == (7, 0, 0) || i.version == (8, 0, 1)]
            }
            HSA_ISA_INFO_DEFAULT_FLOAT_ROUNDING_MODES | HSA_ISA_INFO_BASE_PROFILE_DEFAULT_FLOAT_ROUNDING_MODES => {
                *value.cast::<[bool; 3]>() = [false, false, true]
            }
            HSA_ISA_INFO_FAST_F16_OPERATION => *value.cast::<bool>() = i.version.0 >= 8,
            HSA_ISA_INFO_WORKGROUP_MAX_DIM => *value.cast::<[u16; 3]>() = [1024; 3],
            HSA_ISA_INFO_WORKGROUP_MAX_SIZE => *value.cast::<u32>() = 1024,
            HSA_ISA_INFO_GRID_MAX_DIM => {
                *value.cast::<hsa_dim3_t>() = hsa_dim3_t { x: i32::MAX as u32, y: u16::MAX as u32, z: u16::MAX as u32 }
            }
            HSA_ISA_INFO_GRID_MAX_SIZE => *value.cast::<u64>() = u64::MAX,
            HSA_ISA_INFO_FBARRIER_MAX_SIZE => *value.cast::<u32>() = 32,
            _ => return false,
        }
    }
    true
}

pub unsafe fn hsa_isa_get_info(
    isa: hsa_isa_t,
    attribute: hsa_isa_info_t,
    index: u32,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    // ROCr: only the call convention attributes take an index, and only 0.
    if index != 0 {
        return HSA_STATUS_ERROR_INVALID_INDEX;
    }
    let i = isa!(isa);
    // SAFETY: the caller's value.
    if unsafe { isa_info(i, attribute, value) } { HSA_STATUS_SUCCESS } else { HSA_STATUS_ERROR_INVALID_ARGUMENT }
}

pub unsafe fn hsa_isa_get_info_alt(isa: hsa_isa_t, attribute: hsa_isa_info_t, value: *mut c_void) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let i = isa!(isa);
    // SAFETY: the caller's value.
    if unsafe { isa_info(i, attribute, value) } { HSA_STATUS_SUCCESS } else { HSA_STATUS_ERROR_INVALID_ARGUMENT }
}

pub unsafe fn hsa_isa_get_exception_policies(isa: hsa_isa_t, profile: hsa_profile_t, mask: *mut u16) -> hsa_status_t {
    is_open!();
    bad_ptr!(mask);
    if profile != HSA_PROFILE_BASE && profile != HSA_PROFILE_FULL {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = isa!(isa);
    // SAFETY: checked not null.
    unsafe { *mask = 0 };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_isa_get_round_method(
    isa: hsa_isa_t,
    fp_type: hsa_fp_type_t,
    flush_mode: hsa_flush_mode_t,
    round_method: *mut hsa_round_method_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(round_method);
    if ![HSA_FP_TYPE_16, HSA_FP_TYPE_32, HSA_FP_TYPE_64].contains(&fp_type)
        || ![HSA_FLUSH_MODE_FTZ, HSA_FLUSH_MODE_NON_FTZ].contains(&flush_mode)
    {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = isa!(isa);
    // SAFETY: checked not null.
    unsafe { *round_method = HSA_ROUND_METHOD_SINGLE };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_isa_iterate_wavefronts(
    isa: hsa_isa_t,
    callback: Option<unsafe extern "C" fn(wavefront: hsa_wavefront_t, data: *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let i = isa!(isa);
    let w = i.wavefront();
    // SAFETY: the program's callback with its data.
    unsafe { callback(hsa_wavefront_t { handle: w as *const Wavefront as u64 }, data) }
}

pub unsafe fn hsa_wavefront_get_info(
    wavefront: hsa_wavefront_t,
    attribute: hsa_wavefront_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let Some(w) = crate::isa::wavefronts().iter().find(|w| *w as *const Wavefront as u64 == wavefront.handle) else {
        return HSA_STATUS_ERROR_INVALID_WAVEFRONT;
    };
    match attribute {
        HSA_WAVEFRONT_INFO_SIZE => {
            // SAFETY: checked not null.
            unsafe { *value.cast::<u32>() = w.size };
            HSA_STATUS_SUCCESS
        }
        _ => HSA_STATUS_ERROR_INVALID_ARGUMENT,
    }
}

pub unsafe fn hsa_isa_compatible(code_object_isa: hsa_isa_t, agent_isa: hsa_isa_t, result: *mut bool) -> hsa_status_t {
    is_open!();
    bad_ptr!(result);
    let code = isa!(code_object_isa);
    let agent = isa!(agent_isa);
    // SAFETY: checked not null.
    unsafe { *result = crate::isa::compatible(code, agent, 1) };
    HSA_STATUS_SUCCESS
}
