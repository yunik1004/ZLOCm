//! NVML read directly (`libnvidia-ml.so.1`), the reference zlocm-smi's ROCm SMI and AMD SMI answers are checked
//! against. Only queries: nothing here changes the GPU.

#![allow(dead_code)]

use std::ffi::{CStr, c_char, c_int, c_uint, c_ulonglong, c_void};

type Device = *mut c_void;

/// `nvmlPciInfo_t` (v3).
#[repr(C)]
pub struct PciInfo {
    pub bus_id_legacy: [c_char; 16],
    pub domain: c_uint,
    pub bus: c_uint,
    pub device: c_uint,
    pub pci_device_id: c_uint,
    pub pci_sub_system_id: c_uint,
    pub bus_id: [c_char; 32],
}

/// `nvmlMemory_t`.
#[repr(C)]
#[derive(Default)]
pub struct Memory {
    pub total: c_ulonglong,
    pub free: c_ulonglong,
    pub used: c_ulonglong,
}

#[repr(C)]
#[derive(Default)]
struct Field {
    id: c_uint,
    scope: c_uint,
    timestamp: i64,
    latency: i64,
    kind: c_uint,
    status: c_int,
    value: u64,
}

pub struct Nvml {
    lib: libloading::Library,
}

/// The GPUs as NVML gives them, or `None` without NVML or a GPU.
pub fn open() -> Option<Nvml> {
    // SAFETY: NVML's initialization.
    unsafe {
        let lib = libloading::Library::new("libnvidia-ml.so.1").ok()?;
        let init = *lib.get::<unsafe extern "C" fn() -> c_int>(b"nvmlInit_v2\0").ok()?;
        if init() != 0 {
            return None;
        }
        let n = Nvml { lib };
        (n.count() > 0).then_some(n)
    }
}

impl Nvml {
    fn f<T: Copy>(&self, name: &str) -> T {
        let n = format!("{name}\0");
        // SAFETY: the caller names the function by its C type.
        unsafe { *self.lib.get::<T>(n.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e}")) }
    }

    pub fn ecc_store_validation(&self, d: Device) -> c_int {
        let mut version = [0 as c_char; 16];
        // SAFETY: the functions match nvml.h and the version buffer has the required capacity.
        unsafe {
            let Ok(get) = self.lib.get::<unsafe extern "C" fn(Device, c_uint, *mut c_char, c_uint) -> c_int>(
                b"nvmlDeviceGetInforomVersion\0",
            ) else {
                return 13;
            };
            let code = get(d, 1, version.as_mut_ptr(), version.len() as c_uint);
            if code != 0 {
                return code;
            }
            if version[0] == 0 {
                return 3;
            }
            let Ok(validate) = self.lib.get::<unsafe extern "C" fn(Device) -> c_int>(b"nvmlDeviceValidateInforom\0")
            else {
                return 13;
            };
            validate(d)
        }
    }

    pub fn pcie_error_counters(&self, d: Device) -> [Option<u64>; 4] {
        let mut fields = [95, 169, 177, 174].map(|id| Field { id, ..Field::default() });
        // SAFETY: `fields` contains four `nvmlFieldValue_t` outputs with the requested field IDs.
        let code = unsafe {
            let Ok(get) =
                self.lib.get::<unsafe extern "C" fn(Device, c_int, *mut Field) -> c_int>(b"nvmlDeviceGetFieldValues\0")
            else {
                return [None; 4];
            };
            get(d, fields.len() as c_int, fields.as_mut_ptr())
        };
        if code != 0 {
            return [None; 4];
        }
        fields.map(|f| {
            if f.status != 0 {
                return None;
            }
            match f.kind {
                1 => Some(u64::from(f.value as u32)),
                2 | 3 => Some(f.value),
                6 => Some(u64::from(f.value as u16)),
                _ => None,
            }
        })
    }

    pub fn count(&self) -> u32 {
        let mut n = 0;
        // SAFETY: valid out pointer.
        unsafe { self.f::<unsafe extern "C" fn(*mut c_uint) -> c_int>("nvmlDeviceGetCount_v2")(&mut n) };
        n
    }

    /// The GPUs in PCI order (domain, bus, device), as ROCm SMI numbers them.
    pub fn devices(&self) -> Vec<Device> {
        let get = self.f::<unsafe extern "C" fn(c_uint, *mut Device) -> c_int>("nvmlDeviceGetHandleByIndex_v2");
        let mut v: Vec<Device> = (0..self.count())
            .map(|i| {
                let mut d = std::ptr::null_mut();
                // SAFETY: valid out pointer.
                assert_eq!(unsafe { get(i, &mut d) }, 0);
                d
            })
            .collect();
        v.sort_by_key(|d| {
            let p = self.pci(*d);
            (p.domain, p.bus, p.device)
        });
        v
    }

    pub fn pci(&self, d: Device) -> PciInfo {
        let mut p = PciInfo {
            bus_id_legacy: [0; 16],
            domain: 0,
            bus: 0,
            device: 0,
            pci_device_id: 0,
            pci_sub_system_id: 0,
            bus_id: [0; 32],
        };
        // SAFETY: valid out pointer.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, *mut PciInfo) -> c_int>("nvmlDeviceGetPciInfo_v3")(d, &mut p)
        };
        assert_eq!(r, 0);
        p
    }

    fn string(&self, name: &str, d: Device) -> String {
        let mut b = [0 as c_char; 256];
        // SAFETY: a 256-byte buffer.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, *mut c_char, c_uint) -> c_int>(name)(d, b.as_mut_ptr(), 256)
        };
        assert_eq!(r, 0, "{name}");
        // SAFETY: NUL-terminated by NVML.
        unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned()
    }

    pub fn name(&self, d: Device) -> String {
        self.string("nvmlDeviceGetName", d)
    }

    pub fn uuid(&self, d: Device) -> String {
        self.string("nvmlDeviceGetUUID", d)
    }

    pub fn vbios(&self, d: Device) -> String {
        self.string("nvmlDeviceGetVbiosVersion", d)
    }

    pub fn memory(&self, d: Device) -> Memory {
        let mut m = Memory::default();
        // SAFETY: valid out pointer.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, *mut Memory) -> c_int>("nvmlDeviceGetMemoryInfo")(d, &mut m)
        };
        assert_eq!(r, 0);
        m
    }

    pub fn bar1_total(&self, d: Device) -> u64 {
        let mut m = Memory::default();
        // SAFETY: `nvmlBAR1Memory_t` has `nvmlMemory_t`'s layout.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, *mut Memory) -> c_int>("nvmlDeviceGetBAR1MemoryInfo")(d, &mut m)
        };
        assert_eq!(r, 0);
        m.total
    }

    fn u32(&self, name: &str, d: Device) -> Option<u32> {
        let mut v = 0;
        // SAFETY: valid out pointer.
        let r = unsafe { self.f::<unsafe extern "C" fn(Device, *mut c_uint) -> c_int>(name)(d, &mut v) };
        (r == 0).then_some(v)
    }

    /// The GPU's temperature in °C.
    pub fn temperature(&self, d: Device) -> u32 {
        let mut v = 0;
        // SAFETY: valid out pointer.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, c_uint, *mut c_uint) -> c_int>("nvmlDeviceGetTemperature")(
                d, 0, &mut v,
            )
        };
        assert_eq!(r, 0);
        v
    }

    /// Power in mW.
    pub fn power(&self, d: Device) -> u32 {
        self.u32("nvmlDeviceGetPowerUsage", d).unwrap()
    }

    /// The power limit in mW.
    pub fn power_limit(&self, d: Device) -> u32 {
        self.u32("nvmlDeviceGetPowerManagementLimit", d).unwrap()
    }

    pub fn power_limit_default(&self, d: Device) -> u32 {
        self.u32("nvmlDeviceGetPowerManagementDefaultLimit", d).unwrap()
    }

    /// Energy since the driver loaded, in mJ.
    pub fn energy(&self, d: Device) -> u64 {
        let mut v = 0;
        // SAFETY: valid out pointer.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, *mut c_ulonglong) -> c_int>("nvmlDeviceGetTotalEnergyConsumption")(
                d, &mut v,
            )
        };
        assert_eq!(r, 0);
        v
    }

    /// The current graphics (0) or memory (2) clock in MHz.
    pub fn clock(&self, d: Device, which: u32) -> u32 {
        let mut v = 0;
        // SAFETY: valid out pointer.
        let r = unsafe {
            self.f::<unsafe extern "C" fn(Device, c_uint, *mut c_uint) -> c_int>("nvmlDeviceGetClockInfo")(
                d, which, &mut v,
            )
        };
        assert_eq!(r, 0);
        v
    }

    pub fn max_link(&self, d: Device) -> (u32, u32) {
        (
            self.u32("nvmlDeviceGetMaxPcieLinkGeneration", d).unwrap(),
            self.u32("nvmlDeviceGetMaxPcieLinkWidth", d).unwrap(),
        )
    }

    pub fn fans(&self, d: Device) -> u32 {
        self.u32("nvmlDeviceGetNumFans", d).unwrap_or(0)
    }

    pub fn bus_width(&self, d: Device) -> u32 {
        self.u32("nvmlDeviceGetMemoryBusWidth", d).unwrap()
    }
}
