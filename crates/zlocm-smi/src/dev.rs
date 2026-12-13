//! The GPUs both libraries report: NVML's devices, in NVML's order, which is PCI bus order as ROCm SMI's (it sorts
//! its devices by BDF, `rocm_smi_main.cc`). As zlocm-hip's devices, a GPU is (vendor, device ID, name, graphics
//! version) the kernel architecture's profile (`ZLOCM_ARCH`, gfx950 when unset) and has (PCI location, memory, power,
//! clocks, temperatures) what the NVIDIA GPU has.

use crate::nvml::{self, PciInfo, nvmlDevice_t};
use std::ffi::c_uint;

/// AMD's PCI vendor ID.
pub const AMD_VENDOR_ID: u16 = 0x1002;
/// The vendor name pci.ids gives AMD's ID, which ROCm SMI reports (`rsmi_dev_vendor_name_get`).
pub const AMD_VENDOR_NAME: &str = "Advanced Micro Devices, Inc. [AMD/ATI]";

/// One GPU.
#[derive(Clone, Copy)]
pub struct Dev {
    pub handle: nvmlDevice_t,
    pub pci: PciInfo,
}

// SAFETY: an NVML device handle may be used from any thread (NVML is thread safe).
unsafe impl Send for Dev {}
// SAFETY: as above.
unsafe impl Sync for Dev {}

/// The GPUs NVML finds; `Err` with NVML's error when it cannot be initialized.
pub fn enumerate() -> Result<Vec<Dev>, nvml::nvmlReturn_t> {
    nv!(nvmlInit_v2())?;
    let mut n: c_uint = 0;
    nv!(nvmlDeviceGetCount_v2(&mut n))?;
    let mut devs = Vec::new();
    for i in 0..n {
        let mut handle = std::ptr::null_mut();
        nv!(nvmlDeviceGetHandleByIndex_v2(i, &mut handle))?;
        let mut pci = PciInfo::default();
        nv!(nvmlDeviceGetPciInfo_v3(handle, &mut pci))?;
        devs.push(Dev { handle, pci });
    }
    devs.sort_by_key(|d| d.bdfid());
    Ok(devs)
}

/// `ZLOCM_ARCH`, when set and not empty (as zlocm-hip reads it).
fn arch_env() -> Option<String> {
    std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty())
}

/// Whether devices report the real GPU's name (`ZLOCM_ARCH` unset), as zlocm-hip's do.
pub fn native() -> bool {
    arch_env().is_none()
}

/// The kernel architecture devices are: `ZLOCM_ARCH`, gfx950 when unset or unknown.
pub fn profile() -> &'static zlocm_isa::Profile {
    let name = arch_env().unwrap_or_else(|| "gfx950".into());
    zlocm_isa::profile(&name).or_else(|| zlocm_isa::profile("gfx950")).expect("gfx950 has a profile")
}

impl Dev {
    /// ROCm SMI's BDF id: domain << 32 | bus << 8 | device << 3 | function (`rsmi_dev_pci_id_get`).
    pub fn bdfid(&self) -> u64 {
        (u64::from(self.pci.domain) << 32)
            | (u64::from(self.pci.bus & 0xff) << 8)
            | (u64::from(self.pci.device & 0x1f) << 3)
    }

    /// The PCI address as sysfs names it (`0000:61:00.0`).
    pub fn bdf_string(&self) -> String {
        format!("{:04x}:{:02x}:{:02x}.0", self.pci.domain, self.pci.bus, self.pci.device)
    }

    /// A file of the GPU's PCI device in sysfs, trimmed.
    pub fn sysfs(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(format!("/sys/bus/pci/devices/{}/{file}", self.bdf_string()))
            .ok()
            .map(|s| s.trim().to_string())
    }

    /// A hexadecimal sysfs file (`0x10de`).
    pub fn sysfs_hex(&self, file: &str) -> Option<u64> {
        self.sysfs(file).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok())
    }

    /// The device name: the real GPU's with `ZLOCM_ARCH` unset, the profile's AMD Instinct name otherwise.
    pub fn name(&self) -> String {
        if native() {
            nvml::string(|b, n| nv!(nvmlDeviceGetName(self.handle, b, n))).unwrap_or_default()
        } else {
            profile().device.marketing_name.into()
        }
    }

    /// The PCI device ID of the profile's chip; 0 with `ZLOCM_ARCH` unset, as zlocm-hip's `hipDeviceAttributePciChipId`
    /// (the real GPU's chip is not an AMD one).
    pub fn device_id(&self) -> u16 {
        if native() { 0 } else { profile().device.pci_chip_id.unwrap_or(0) as u16 }
    }

    /// NVML's UUID's 16 bytes.
    pub fn uuid_bytes(&self) -> [u8; 16] {
        let s = nvml::string(|b, n| nv!(nvmlDeviceGetUUID(self.handle, b, n))).unwrap_or_default();
        let hex: String = s.trim_start_matches("GPU-").chars().filter(char::is_ascii_hexdigit).collect();
        let mut out = [0u8; 16];
        for (i, o) in out.iter_mut().enumerate() {
            *o = hex.get(2 * i..2 * i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
        }
        out
    }

    /// The 64-bit unique ID (the first half of the UUID), which ROCm SMI reads from `unique_id`.
    pub fn unique_id(&self) -> u64 {
        u64::from_be_bytes(self.uuid_bytes()[..8].try_into().unwrap())
    }

    /// The NUMA node of the GPU's PCI device (-1 when it has none).
    pub fn numa_node(&self) -> i32 {
        self.sysfs("numa_node").and_then(|s| s.parse().ok()).unwrap_or(-1)
    }

    /// The DRM render node minor of the GPU (`/sys/class/drm/renderD*` whose device is this one).
    pub fn render_minor(&self) -> Option<u32> {
        drm_minor("renderD", &self.bdf_string())
    }

    /// The DRM card number of the GPU (`/sys/class/drm/card*`).
    pub fn card(&self) -> Option<u32> {
        drm_minor("card", &self.bdf_string())
    }
}

fn drm_minor(prefix: &str, bdf: &str) -> Option<u32> {
    std::fs::read_dir("/sys/class/drm").ok()?.flatten().find_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let n: u32 = name.strip_prefix(prefix)?.parse().ok()?;
        let target = std::fs::read_link(e.path().join("device")).ok()?;
        (target.file_name()?.to_string_lossy() == bdf).then_some(n)
    })
}

/// The number of NUMA nodes (CPU nodes of the KFD topology come first, one per NUMA node).
pub fn numa_nodes() -> u32 {
    std::fs::read_dir("/sys/devices/system/node")
        .map(|d| {
            d.flatten()
                .filter(|e| {
                    e.file_name().to_string_lossy().strip_prefix("node").is_some_and(|n| n.parse::<u32>().is_ok())
                })
                .count() as u32
        })
        .unwrap_or(1)
        .max(1)
}

/// The ACPI distance between NUMA nodes `a` and `b`, which the KFD gives CPU-to-CPU links as their weight.
pub fn numa_distance(a: u32, b: u32) -> Option<u64> {
    let s = std::fs::read_to_string(format!("/sys/devices/system/node/node{a}/distance")).ok()?;
    s.split_whitespace().nth(b as usize)?.parse().ok()
}

/// The PCIe transfer rate of a generation in MT/s.
pub fn pcie_gen_rate(gen_: u32) -> u32 {
    match gen_ {
        1 => 2500,
        2 => 5000,
        3 => 8000,
        4 => 16000,
        5 => 32000,
        6 => 64000,
        _ => 0,
    }
}

/// The monotonic clock in nanoseconds (`CLOCK_MONOTONIC`), the clock ROCm SMI timestamps with.
pub fn now_ns() -> u64 {
    let mut ts = libc_timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid timespec.
    unsafe { clock_gettime(1, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

#[repr(C)]
struct libc_timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

unsafe extern "C" {
    fn clock_gettime(clock: i32, ts: *mut libc_timespec) -> i32;
    pub fn geteuid() -> u32;
}

/// Whether the process runs as root, which ROCm SMI requires of every setter (`REQUIRE_ROOT_ACCESS`).
pub fn root() -> bool {
    // SAFETY: no preconditions.
    unsafe { geteuid() == 0 }
}

/// A CUDA device attribute of `d` (`cuDeviceGetAttribute` of the device at its PCI location), from the CUDA driver
/// loaded on first use; `None` without one.
pub fn cuda_attribute(d: &Dev, attribute: i32) -> Option<i32> {
    type Init = unsafe extern "C" fn(u32) -> i32;
    type ByBus = unsafe extern "C" fn(*mut i32, *const std::ffi::c_char) -> i32;
    type Attr = unsafe extern "C" fn(*mut i32, i32, i32) -> i32;
    struct Cuda {
        by_bus: ByBus,
        attr: Attr,
        _lib: libloading::Library,
    }
    static CUDA: std::sync::OnceLock<Option<Cuda>> = std::sync::OnceLock::new();
    let cuda = CUDA.get_or_init(|| {
        // SAFETY: libcuda's entry points have these signatures (cuda.h).
        unsafe {
            let lib = libloading::Library::new("libcuda.so.1").ok()?;
            let init = *lib.get::<Init>(b"cuInit\0").ok()?;
            let by_bus = *lib.get::<ByBus>(b"cuDeviceGetByPCIBusId\0").ok()?;
            let attr = *lib.get::<Attr>(b"cuDeviceGetAttribute\0").ok()?;
            (init(0) == 0).then_some(Cuda { by_bus, attr, _lib: lib })
        }
    });
    let cuda = cuda.as_ref()?;
    let bus = std::ffi::CString::new(d.bdf_string()).ok()?;
    let (mut dev, mut v) = (0, 0);
    // SAFETY: valid out pointers and a NUL-terminated bus id.
    unsafe { ((cuda.by_bus)(&mut dev, bus.as_ptr()) == 0 && (cuda.attr)(&mut v, attribute, dev) == 0).then_some(v) }
}

/// `CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT` and `CU_DEVICE_ATTRIBUTE_L2_CACHE_SIZE`.
pub const CU_MULTIPROCESSOR_COUNT: i32 = 16;
pub const CU_L2_CACHE_SIZE: i32 = 38;

impl Dev {
    /// The compute units, as zlocm-hip's `multiProcessorCount`: the GPU's SMs when native, the profile's CUs
    /// otherwise.
    pub fn compute_units(&self) -> Option<u32> {
        if native() {
            cuda_attribute(self, CU_MULTIPROCESSOR_COUNT).map(|n| n as u32)
        } else {
            Some(profile().device.compute_units.unwrap_or(256))
        }
    }
}
