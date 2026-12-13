//! The runtime: its reference count (`hsa_init`, `hsa_shut_down`) and the topology it finds at the first
//! `hsa_init`: one CPU agent (node 0) and one GPU agent per HIP device (nodes 1...), each with the memory pools ROCr
//! gives such an agent (`CpuAgent::InitRegionList`, `GpuAgent::InitRegionList`) and its caches.
//!
//! Handles (agents, pools, caches, ISAs) are the addresses of objects made once and kept for the life of the
//! process, as ROCr's are the addresses of its objects.

use crate::hip;
use crate::isa::Isa;
use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use zlocm_hip_sys::*;
use zlocm_hsa_sys::*;

/// What kind of agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cpu,
    /// A GPU: its HIP device.
    Gpu(c_int),
}

/// A memory pool (region): what ROCr's `MemoryRegion` constructor takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Fine,
    ExtendedFine,
    Kernarg,
    Coarse,
    /// The GPU's LDS (the group segment): not allocatable.
    Group,
}

/// A memory pool, also its region (ROCr's regions and pools are the same objects).
#[derive(Debug)]
pub struct Pool {
    pub owner: &'static Agent,
    pub grain: Grain,
    /// Bytes (the system's memory, or the GPU's).
    pub size: u64,
}

impl Pool {
    /// System memory (a CPU agent's pool).
    pub fn system(&self) -> bool {
        self.owner.kind == Kind::Cpu
    }

    /// Device memory (a GPU agent's global pool).
    pub fn local(&self) -> bool {
        !self.system() && self.grain != Grain::Group
    }

    pub fn handle(&'static self) -> u64 {
        self as *const Pool as u64
    }

    /// The pool of a handle, if it is one.
    pub fn of(handle: u64) -> Option<&'static Pool> {
        topology().ok()?.pools.iter().copied().find(|p| p.handle() == handle)
    }
}

/// A cache of an agent.
#[derive(Debug)]
pub struct Cache {
    /// `"<agent name> L<level>"`, NUL-terminated.
    pub name: String,
    pub level: u8,
    /// Bytes.
    pub size: u32,
}

/// What a GPU agent reports, read from its HIP device once.
#[derive(Debug, Default)]
pub struct GpuInfo {
    pub arch: String,
    pub product: String,
    pub wave: u32,
    pub compute_units: u32,
    pub physical_cus: u32,
    /// The mask allowed by the underlying HIP device, including `ROC_GLOBAL_CU_MASK`.
    pub cu_mask: Vec<u32>,
    /// The additional restriction for this AQL agent, already intersected with the HIP device mask.
    pub hsa_cu_mask: Option<Vec<u32>>,
    pub skip_cu_mask_init: bool,
    pub cooperative_cus: u32,
    pub max_clock_mhz: u32,
    pub memory_clock_mhz: u32,
    pub memory_width: u32,
    pub chip_id: u32,
    pub pci_domain: u32,
    pub bdf: u32,
    pub uuid: u64,
    pub l2: u32,
    pub xccs: u32,
    pub threads_per_cu: u32,
    pub cooperative: bool,
    pub memory: u64,
    pub integrated: bool,
    pub managed: bool,
    pub lds: u32,
}

/// What the CPU agent reports, read from `/proc` and `/sys` once.
#[derive(Debug, Default)]
pub struct CpuInfo {
    pub name: String,
    pub cores: u32,
    pub max_clock_mhz: u32,
    pub memory: u64,
}

/// An agent.
#[derive(Debug)]
pub struct Agent {
    pub kind: Kind,
    pub node: u32,
    pub gpu: GpuInfo,
    pub cpu: CpuInfo,
    pub isa: Option<&'static Isa>,
    pub pools: OnceLock<Vec<&'static Pool>>,
    pub caches: Vec<Cache>,
}

impl Agent {
    pub fn handle(&'static self) -> hsa_agent_t {
        hsa_agent_t { handle: self as *const Agent as u64 }
    }

    /// The agent of a handle, if it is one.
    pub fn of(agent: hsa_agent_t) -> Option<&'static Agent> {
        topology().ok()?.agents.iter().copied().find(|a| a.handle().handle == agent.handle)
    }

    pub fn pools(&self) -> &[&'static Pool] {
        self.pools.get().map(Vec::as_slice).unwrap_or_default()
    }

    /// The HIP device of a GPU agent.
    pub fn device(&self) -> Option<c_int> {
        match self.kind {
            Kind::Gpu(d) => Some(d),
            Kind::Cpu => None,
        }
    }

    pub(crate) fn cluster_workgroups(&self) -> u32 {
        if self.isa.is_some_and(|isa| isa.processor() == "gfx1250") {
            zlocm_isa::GFX1250_MAX_CLUSTER_WORKGROUPS
        } else {
            1
        }
    }
}

/// Every agent, CPU first, and every pool.
pub struct Topology {
    pub agents: Vec<&'static Agent>,
    pub pools: Vec<&'static Pool>,
}

impl Topology {
    pub fn cpu(&self) -> &'static Agent {
        self.agents[0]
    }

    /// The GPU agent of a HIP device.
    pub fn gpu(&self, device: c_int) -> Option<&'static Agent> {
        self.agents.iter().copied().find(|a| a.kind == Kind::Gpu(device))
    }
}

/// The topology, found once (at the first `hsa_init` or first use).
pub fn topology() -> Result<&'static Topology, hsa_status_t> {
    static T: OnceLock<Topology> = OnceLock::new();
    Ok(T.get_or_init(discover))
}

fn discover() -> Topology {
    let mut agents: Vec<&'static Agent> = Vec::new();
    let cpu = Box::leak(Box::new(Agent {
        kind: Kind::Cpu,
        node: 0,
        gpu: GpuInfo::default(),
        cpu: cpu_info(),
        isa: None,
        pools: OnceLock::new(),
        caches: cpu_caches(),
    }));
    agents.push(cpu);
    let mut count = 0;
    if let Ok(h) = hip::hip() {
        // SAFETY: a valid out-pointer.
        if unsafe { (h.hipGetDeviceCount)(&mut count) } != hipSuccess {
            count = 0;
        }
    }
    let gpus: Vec<_> = (0..count).filter_map(|device| gpu_info(device).ok().map(|gpu| (device, gpu))).collect();
    let max_cus = gpus.iter().map(|(_, gpu)| gpu.physical_cus).max().unwrap_or(0);
    let mut cu_masks = std::env::var("HSA_CU_MASK")
        .ok()
        .map_or_else(Default::default, |text| zlocm_isa::hsa_cu_mask::parse(&text, count.max(0) as u32, max_cus));
    let skip_cu_mask_init = std::env::var("HSA_CU_MASK_SKIP_INIT").is_ok_and(|value| value == "1");
    let coop_cu_count = std::env::var("HSA_COOP_CU_COUNT").is_ok_and(|value| value == "1");
    for (device, mut gpu) in gpus {
        if let Some(restriction) = cu_masks.remove(&(device as u32)) {
            let mask =
                gpu.cu_mask.iter().enumerate().map(|(word, value)| value & restriction.get(word).copied().unwrap_or(0));
            gpu.hsa_cu_mask = Some(mask.collect());
            gpu.skip_cu_mask_init = skip_cu_mask_init;
            if coop_cu_count {
                gpu.cooperative_cus = 0;
            }
        }
        let isa = crate::isa::for_device(&gpu.arch, gpu.wave);
        let caches = if gpu.l2 != 0 {
            vec![Cache { name: format!("{} L2\0", isa.processor()), level: 2, size: gpu.l2 }]
        } else {
            Vec::new()
        };
        agents.push(Box::leak(Box::new(Agent {
            kind: Kind::Gpu(device),
            node: agents.len() as u32,
            gpu,
            cpu: CpuInfo::default(),
            isa: Some(isa),
            pools: OnceLock::new(),
            caches,
        })));
    }
    let mut pools = Vec::new();
    for &agent in &agents {
        let grains: &[Grain] = match agent.kind {
            // Fine, extended fine, kernarg and (not an APU) coarse grained system memory.
            Kind::Cpu => &[Grain::Fine, Grain::ExtendedFine, Grain::Kernarg, Grain::Coarse],
            // Coarse and extended fine grained VRAM, then the LDS; fine grained VRAM is not user visible on a
            // GPU outside an XGMI hive.
            Kind::Gpu(_) => &[Grain::Coarse, Grain::ExtendedFine, Grain::Group],
        };
        let size = match agent.kind {
            Kind::Cpu => agent.cpu.memory,
            Kind::Gpu(_) => agent.gpu.memory,
        };
        let own: Vec<&'static Pool> = grains
            .iter()
            .map(|&grain| {
                let size = if grain == Grain::Group { u64::from(agent.gpu.lds) } else { size };
                &*Box::leak(Box::new(Pool { owner: agent, grain, size }))
            })
            .collect();
        pools.extend(own.iter().copied());
        let _ = agent.pools.set(own);
    }
    Topology { agents, pools }
}

fn gpu_info(device: c_int) -> Result<GpuInfo, hipError_t> {
    hip::on_device(device, |h| {
        let attr = |a: hipDeviceAttribute_t| {
            let mut v = 0;
            // SAFETY: a valid out-pointer.
            unsafe { (h.hipDeviceGetAttribute)(&mut v, a, device) };
            v as u32
        };
        let mut p = hipDeviceProp_tR0600::default();
        // SAFETY: a valid out-pointer.
        hip::check(unsafe { (h.hipGetDevicePropertiesR0600)(&mut p, device) })?;
        let text = |b: &[std::ffi::c_char]| {
            let b: Vec<u8> = b.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
            String::from_utf8_lossy(&b).into_owned()
        };
        let mut uuid = hipUUID::default();
        // SAFETY: a valid out-pointer.
        unsafe { (h.hipDeviceGetUuid)(&mut uuid, device) };
        let uuid_bytes: Vec<u8> = uuid.bytes.iter().map(|&b| b as u8).collect();
        let (bus, dev) = (attr(hipDeviceAttributePciBusId), attr(hipDeviceAttributePciDeviceId));
        let physical_cus = attr(hipDeviceAttributePhysicalMultiProcessorCount).max(p.multiProcessorCount as u32);
        let mut cu_mask = vec![0u32; physical_cus.div_ceil(32) as usize];
        // SAFETY: the slice covers the device's physical mask, including high bits left by a global mask.
        if unsafe { (h.hipExtStreamGetCUMask)(std::ptr::null_mut(), cu_mask.len() as u32, cu_mask.as_mut_ptr()) }
            != hipSuccess
        {
            for (word, mask) in cu_mask.iter_mut().enumerate() {
                let bits = (physical_cus - word as u32 * 32).min(32);
                *mask = ((1u64 << bits) - 1) as u32;
            }
        }
        Ok(GpuInfo {
            arch: text(&p.gcnArchName),
            product: text(&p.name),
            wave: p.warpSize as u32,
            compute_units: p.multiProcessorCount as u32,
            physical_cus,
            cu_mask,
            hsa_cu_mask: None,
            skip_cu_mask_init: false,
            cooperative_cus: p.multiProcessorCount as u32,
            max_clock_mhz: (p.clockRate / 1000) as u32,
            memory_clock_mhz: (p.memoryClockRate / 1000) as u32,
            memory_width: p.memoryBusWidth as u32,
            chip_id: attr(hipDeviceAttributePciChipId),
            pci_domain: attr(hipDeviceAttributePciDomainID),
            bdf: (bus << 8) | (dev << 3),
            uuid: u64::from_be_bytes(uuid_bytes[..8].try_into().unwrap_or_default()),
            l2: p.l2CacheSize as u32,
            xccs: attr(hipDeviceAttributeNumberOfXccs).max(1),
            threads_per_cu: p.maxThreadsPerMultiProcessor as u32,
            cooperative: p.cooperativeLaunch != 0,
            memory: p.totalGlobalMem as u64,
            integrated: p.integrated != 0,
            managed: p.managedMemory != 0,
            lds: p.sharedMemPerBlock as u32,
        })
    })?
}

/// The value of `key` in a `/proc` file of `key: value` lines.
fn proc_value(file: &str, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines()
        .find(|l| l.split(':').next().map(str::trim) == Some(key))
        .and_then(|l| l.split_once(':').map(|(_, v)| v.trim().to_string()))
}

fn cpu_info() -> CpuInfo {
    let mhz = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .ok()
        .and_then(|k| k.trim().parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32)
        .or_else(|| proc_value("/proc/cpuinfo", "cpu MHz").and_then(|m| m.parse::<f64>().ok()).map(|m| m as u32))
        .unwrap_or(0);
    let kib = proc_value("/proc/meminfo", "MemTotal")
        .and_then(|v| v.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()))
        .unwrap_or(0);
    CpuInfo {
        name: proc_value("/proc/cpuinfo", "model name").unwrap_or_default(),
        cores: std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1),
        max_clock_mhz: mhz,
        memory: kib * 1024,
    }
}

/// The CPU's data and unified caches, one per level (`CpuAgent::InitCacheList` keeps the D-caches).
fn cpu_caches() -> Vec<Cache> {
    let name = proc_value("/proc/cpuinfo", "model name").unwrap_or_default();
    let mut caches: Vec<Cache> = Vec::new();
    for i in 0..16 {
        let dir = format!("/sys/devices/system/cpu/cpu0/cache/index{i}");
        let Ok(kind) = std::fs::read_to_string(format!("{dir}/type")) else { break };
        if kind.trim() == "Instruction" {
            continue;
        }
        let level = std::fs::read_to_string(format!("{dir}/level")).ok().and_then(|l| l.trim().parse::<u8>().ok());
        let size = std::fs::read_to_string(format!("{dir}/size")).ok().and_then(|s| {
            let s = s.trim();
            s.strip_suffix('K')
                .and_then(|k| k.parse::<u32>().ok())
                .map(|k| k * 1024)
                .or_else(|| s.strip_suffix('M').and_then(|m| m.parse::<u32>().ok()).map(|m| m * 1024 * 1024))
        });
        if let (Some(level), Some(size)) = (level, size)
            && !caches.iter().any(|c| c.level == level)
        {
            caches.push(Cache { name: format!("{name} L{level}\0"), level, size });
        }
    }
    caches
}

static REFS: AtomicU32 = AtomicU32::new(0);
static LOCK: Mutex<()> = Mutex::new(());
static HIP_SEEN: AtomicBool = AtomicBool::new(false);

/// `hsa_init`: counts a reference; the first finds the topology.
pub fn acquire() -> hsa_status_t {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if REFS.load(Ordering::Relaxed) == i32::MAX as u32 {
        return HSA_STATUS_ERROR_REFCOUNT_OVERFLOW;
    }
    if topology().is_err() {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    }
    REFS.fetch_add(1, Ordering::AcqRel);
    HSA_STATUS_SUCCESS
}

/// `hsa_shut_down`: releases a reference; the last runs the system event handlers' shutdown event.
pub fn release() -> hsa_status_t {
    let lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    match REFS.load(Ordering::Acquire) {
        0 => HSA_STATUS_ERROR_NOT_INITIALIZED,
        1 => {
            crate::system::shutdown_event();
            REFS.store(0, Ordering::Release);
            let counted = crate::queue::detach_counted();
            drop(lock);
            counted.finish();
            HSA_STATUS_SUCCESS
        }
        _ => {
            REFS.fetch_sub(1, Ordering::AcqRel);
            HSA_STATUS_SUCCESS
        }
    }
}

/// Whether the runtime is open (ROCr's `IS_OPEN`): initialized by `hsa_init`, or by the HIP runtime of the
/// process, which initializes the HSA runtime it runs on when it loads (ROCr's HIP does; zlocm's HIP does not
/// call `hsa_init`, so its presence stands for that reference).
pub fn initialized() -> bool {
    if REFS.load(Ordering::Acquire) > 0 || HIP_SEEN.load(Ordering::Relaxed) {
        return true;
    }
    if hip::loaded() {
        HIP_SEEN.store(true, Ordering::Relaxed);
        return true;
    }
    false
}

/// `HSA_STATUS_ERROR_NOT_INITIALIZED` unless the runtime is open.
macro_rules! is_open {
    () => {
        if !$crate::runtime::initialized() {
            return zlocm_hsa_sys::HSA_STATUS_ERROR_NOT_INITIALIZED;
        }
    };
}
pub(crate) use is_open;

/// `HSA_STATUS_ERROR_INVALID_ARGUMENT` for a null pointer.
macro_rules! bad_ptr {
    ($($p:expr),*) => {
        $(if $p.is_null() {
            return zlocm_hsa_sys::HSA_STATUS_ERROR_INVALID_ARGUMENT;
        })*
    };
}
pub(crate) use bad_ptr;

/// The agent of a handle, or `HSA_STATUS_ERROR_INVALID_AGENT`.
macro_rules! agent {
    ($a:expr) => {
        match $crate::runtime::Agent::of($a) {
            Some(a) => a,
            None => return zlocm_hsa_sys::HSA_STATUS_ERROR_INVALID_AGENT,
        }
    };
}
pub(crate) use agent;
