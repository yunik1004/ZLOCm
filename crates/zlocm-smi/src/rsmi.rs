//! ROCm SMI (`librocm_smi64.so.1`, and the copy libamd_smi is built on) on NVML. Arguments are checked in ROCm SMI
//! 7.2.4's order (`rocm_smi.cc`): a device index out of range is `RSMI_STATUS_INVALID_ARGS`
//! (`CHECK_DV_IND_RANGE`), a null result pointer `RSMI_STATUS_INVALID_ARGS` for a query the device supports and
//! `RSMI_STATUS_NOT_SUPPORTED` for one it does not (`CHK_SUPPORT`), and a setter needs root
//! (`REQUIRE_ROOT_ACCESS`, `RSMI_STATUS_PERMISSION`). A query NVML has no counterpart for is
//! `RSMI_STATUS_NOT_SUPPORTED`, which ROCm SMI returns where the GPU's driver lacks the sysfs file it reads.

// The C functions' safety contract is the C API's: the pointers the caller passes are valid for what the API
// documents.
#![allow(clippy::missing_safety_doc)]

use crate::dev::{self, Dev};
use crate::metrics;
use crate::nvml::{self, nvmlReturn_t};
use std::collections::BTreeMap;
use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use std::sync::{Arc, Mutex, MutexGuard};
use zlocm_smi_sys::*;

use rsmi_status_t::*;
pub type S = rsmi_status_t::Type;

library_entry!(crate::entry::Rsmi);

/// ROCm SMI's version (`rsmi_version_get` of ROCm 7.2.4's library).
pub const VERSION: (u32, u32, u32) = (7, 8, 0);

/// What `rsmi_init` set up: its reference count and the devices.
pub struct State {
    pub refs: i32,
    pub devs: Vec<Dev>,
    funcs: Vec<Arc<Funcs>>,
    events: BTreeMap<u32, Events>,
}

/// A device's event notification (`rsmi_event_notification_init`): an NVML event set and the ROCm SMI events
/// its mask enables.
struct Events {
    set: nvml::nvmlEventSet_t,
    mask: u64,
}

// SAFETY: NVML event sets may be used from any thread.
unsafe impl Send for Events {}

pub fn state() -> MutexGuard<'static, State> {
    static STATE: Mutex<State> =
        Mutex::new(State { refs: 0, devs: Vec::new(), funcs: Vec::new(), events: BTreeMap::new() });
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The device of index `dv_ind` (`RSMI_STATUS_INVALID_ARGS` past the last).
pub fn dev(dv_ind: u32) -> Result<Dev, S> {
    state().devs.get(dv_ind as usize).copied().ok_or(RSMI_STATUS_INVALID_ARGS)
}

/// The ROCm SMI status of an NVML error.
pub fn status(e: nvmlReturn_t) -> S {
    match e {
        nvml::ERROR_INVALID_ARGUMENT => RSMI_STATUS_INVALID_ARGS,
        nvml::ERROR_NO_PERMISSION => RSMI_STATUS_PERMISSION,
        nvml::ERROR_NOT_FOUND => RSMI_STATUS_NOT_FOUND,
        nvml::ERROR_INSUFFICIENT_SIZE => RSMI_STATUS_INSUFFICIENT_SIZE,
        nvml::ERROR_TIMEOUT => RSMI_STATUS_NO_DATA,
        _ => RSMI_STATUS_NOT_SUPPORTED,
    }
}

/// Runs `f` and converts its result.
fn run(f: impl FnOnce() -> Result<(), S>) -> S {
    match f() {
        Ok(()) => RSMI_STATUS_SUCCESS,
        Err(s) => s,
    }
}

/// `CHK_SUPPORT`: the device, and the result pointer, which null makes `RSMI_STATUS_INVALID_ARGS` when `supported`
/// and `RSMI_STATUS_NOT_SUPPORTED` otherwise.
fn chk<T>(dv_ind: u32, out: Option<T>, supported: impl FnOnce(&Dev) -> bool) -> Result<(Dev, T), S> {
    let d = dev(dv_ind)?;
    match out {
        Some(o) => Ok((d, o)),
        None if supported(&d) => Err(RSMI_STATUS_INVALID_ARGS),
        None => Err(RSMI_STATUS_NOT_SUPPORTED),
    }
}

/// `REQUIRE_ROOT_ACCESS` after the device check.
fn setter(dv_ind: u32) -> Result<Dev, S> {
    let d = dev(dv_ind)?;
    if !dev::root() {
        return Err(RSMI_STATUS_PERMISSION);
    }
    Ok(d)
}

/// Writes `s` to `buf` of `len` bytes as ROCm SMI does (`strncpy` and a terminating 0); `RSMI_STATUS_INSUFFICIENT_SIZE`
/// when it was cut.
/// Copies `s` into the caller's buffer of `len` bytes, NUL-terminated, as much of it as fits.
///
/// # Safety
/// `buf` is null or points to `len` writable bytes.
pub unsafe fn copy_str(buf: *mut c_char, len: usize, s: &str) -> Result<(), S> {
    if buf.is_null() || len == 0 {
        return Err(RSMI_STATUS_INVALID_ARGS);
    }
    let bytes = s.as_bytes();
    let n = bytes.len().min(len - 1);
    // SAFETY: the caller passes a buffer of `len` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), buf, n);
        *buf.add(n) = 0;
    }
    if bytes.len() >= len { Err(RSMI_STATUS_INSUFFICIENT_SIZE) } else { Ok(()) }
}

fn nvu32(f: impl FnOnce(&mut c_uint) -> Result<(), nvmlReturn_t>) -> Result<u32, S> {
    let mut v = 0;
    f(&mut v).map_err(status)?;
    Ok(v)
}

// ---- Initialization ------------------------------------------------------------------------------------------

pub fn rsmi_init(_init_flags: u64) -> S {
    let mut st = state();
    if st.refs == i32::MAX {
        return RSMI_STATUS_REFCOUNT_OVERFLOW;
    }
    if st.refs == 0 {
        match dev::enumerate() {
            Ok(devs) => {
                st.funcs = devs.iter().map(|d| Arc::new(supported_funcs(d))).collect();
                st.devs = devs;
            }
            // Without a GPU driver ROCm SMI's initialization throws, which rsmi_init reports as an init error.
            Err(_) => return RSMI_STATUS_INIT_ERROR,
        }
    }
    st.refs += 1;
    RSMI_STATUS_SUCCESS
}

pub fn rsmi_shut_down() -> S {
    let mut st = state();
    if st.refs == 0 {
        return RSMI_STATUS_INIT_ERROR;
    }
    st.refs -= 1;
    if st.refs == 0 {
        for (_, e) in std::mem::take(&mut st.events) {
            let _ = nv!(nvmlEventSetFree(e.set));
        }
        st.devs.clear();
        st.funcs.clear();
        let _ = nv!(nvmlShutdown());
    }
    RSMI_STATUS_SUCCESS
}

pub fn rsmi_num_monitor_devices(num_devices: Option<&mut u32>) -> S {
    let Some(n) = num_devices else { return RSMI_STATUS_INVALID_ARGS };
    *n = state().devs.len() as u32;
    RSMI_STATUS_SUCCESS
}

// ---- Identification ------------------------------------------------------------------------------------------

pub fn rsmi_dev_id_get(dv_ind: u32, id: Option<&mut u16>) -> S {
    run(|| {
        let (d, id) = chk(dv_ind, id, |_| true)?;
        *id = d.device_id();
        Ok(())
    })
}

pub fn rsmi_dev_revision_get(dv_ind: u32, revision: Option<&mut u16>) -> S {
    run(|| {
        let (d, r) = chk(dv_ind, revision, |d| d.sysfs_hex("revision").is_some())?;
        *r = d.sysfs_hex("revision").ok_or(RSMI_STATUS_NOT_SUPPORTED)? as u16;
        Ok(())
    })
}

/// The SKU is read from the VBIOS part number of AMD boards (`product_number`); an NVIDIA board has none.
pub fn rsmi_dev_sku_get(dv_ind: u32, sku: Option<&mut u16>) -> S {
    run(|| {
        chk(dv_ind, sku, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_vendor_id_get(dv_ind: u32, id: Option<&mut u16>) -> S {
    run(|| {
        let (_, id) = chk(dv_ind, id, |_| true)?;
        *id = dev::AMD_VENDOR_ID;
        Ok(())
    })
}

pub unsafe fn rsmi_dev_name_get(dv_ind: u32, name: *mut c_char, len: usize) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        if name.is_null() || len == 0 {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        // SAFETY: the caller's buffer of that length.
        unsafe { copy_str(name, len, &d.name()) }
    })
}

pub unsafe fn rsmi_dev_brand_get(dv_ind: u32, brand: *mut c_char, len: u32) -> S {
    // SAFETY: the caller's buffer.
    unsafe { rsmi_dev_name_get(dv_ind, brand, len as usize) }
}

pub unsafe fn rsmi_dev_vendor_name_get(dv_ind: u32, name: *mut c_char, len: usize) -> S {
    run(|| {
        dev(dv_ind)?;
        // SAFETY: the caller's buffer of that length.
        unsafe { copy_str(name, len, dev::AMD_VENDOR_NAME) }
    })
}

pub unsafe fn rsmi_dev_market_name_get(dv_ind: u32, market_name: *mut c_char, len: u32) -> S {
    // SAFETY: the caller's buffer.
    unsafe { rsmi_dev_name_get(dv_ind, market_name, len as usize) }
}

/// The VRAM vendor is the amdgpu driver's `mem_info_vram_vendor`, which NVIDIA's has no counterpart of.
pub fn rsmi_dev_vram_vendor_get(dv_ind: u32, brand: *mut c_char, len: u32) -> S {
    run(|| {
        dev(dv_ind)?;
        if brand.is_null() || len == 0 {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub unsafe fn rsmi_dev_serial_number_get(dv_ind: u32, serial_num: *mut c_char, len: u32) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        if serial_num.is_null() || len == 0 {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        let s = nvml::string(|b, n| nv!(nvmlDeviceGetSerial(d.handle, b, n))).map_err(status)?;
        // SAFETY: the caller's buffer of that length.
        unsafe { copy_str(serial_num, len as usize, &s) }
    })
}

pub fn rsmi_dev_subsystem_id_get(dv_ind: u32, id: Option<&mut u16>) -> S {
    run(|| {
        let (d, id) = chk(dv_ind, id, |_| true)?;
        *id = (d.pci.pci_sub_system_id >> 16) as u16;
        Ok(())
    })
}

pub unsafe fn rsmi_dev_subsystem_name_get(dv_ind: u32, name: *mut c_char, len: usize) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        // SAFETY: the caller's buffer of that length.
        unsafe { copy_str(name, len, &d.name()) }
    })
}

pub fn rsmi_dev_drm_render_minor_get(dv_ind: u32, minor: Option<&mut u32>) -> S {
    run(|| {
        let (d, m) = chk(dv_ind, minor, |d| d.render_minor().is_some())?;
        *m = d.render_minor().ok_or(RSMI_STATUS_INIT_ERROR)?;
        Ok(())
    })
}

pub fn rsmi_dev_subsystem_vendor_id_get(dv_ind: u32, id: Option<&mut u16>) -> S {
    run(|| {
        let (d, id) = chk(dv_ind, id, |_| true)?;
        *id = d.pci.pci_sub_system_id as u16;
        Ok(())
    })
}

pub fn rsmi_dev_unique_id_get(dv_ind: u32, id: Option<&mut u64>) -> S {
    run(|| {
        let (d, id) = chk(dv_ind, id, |_| true)?;
        *id = d.unique_id();
        Ok(())
    })
}

/// The XGMI physical (OAM) ID: GPUs without XGMI have none.
pub fn rsmi_dev_xgmi_physical_id_get(dv_ind: u32, id: Option<&mut u16>) -> S {
    run(|| {
        chk(dv_ind, id, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

/// The KFD's GPU id of the device: a hash of its location, as the KFD derives one from the device's properties.
pub fn kfd_gpu_id(d: &Dev) -> u64 {
    let mut h: u32 = 0x811c_9dc5;
    for b in d.bdfid().to_le_bytes().iter().chain(&d.unique_id().to_le_bytes()) {
        h = (h ^ u32::from(*b)).wrapping_mul(0x0100_0193);
    }
    u64::from(h & 0xffff).max(1)
}

pub fn rsmi_dev_guid_get(dv_ind: u32, guid: Option<&mut u64>) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        let g = guid.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        *g = kfd_gpu_id(&d);
        Ok(())
    })
}

/// The KFD node of device `i`: CPU nodes come first, one per NUMA node.
pub fn node_id(i: u32) -> u32 {
    dev::numa_nodes() + i
}

pub fn rsmi_dev_node_id_get(dv_ind: u32, node_id_: Option<&mut u32>) -> S {
    run(|| {
        dev(dv_ind)?;
        *node_id_.ok_or(RSMI_STATUS_INVALID_ARGS)? = node_id(dv_ind);
        Ok(())
    })
}

pub fn rsmi_dev_device_identifiers_get(dv_ind: u32, identifiers: Option<&mut rsmi_device_identifiers_t>) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        let id = identifiers.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        *id = rsmi_device_identifiers_t {
            card_index: d.card().unwrap_or(u32::MAX),
            drm_render_minor: d.render_minor().unwrap_or(u32::MAX),
            bdfid: d.bdfid(),
            kfd_gpu_id: kfd_gpu_id(&d),
            partition_id: 0,
            smi_device_id: dv_ind,
            reserved: [0; 10],
        };
        Ok(())
    })
}

// ---- PCIe ----------------------------------------------------------------------------------------------------

/// The PCIe link: (current generation, current width, maximum generation, maximum width).
pub fn pcie_link(d: &Dev) -> Result<(u32, u32, u32, u32), S> {
    let cg = nvu32(|v| nv!(nvmlDeviceGetCurrPcieLinkGeneration(d.handle, v)))?;
    let cw = nvu32(|v| nv!(nvmlDeviceGetCurrPcieLinkWidth(d.handle, v)))?;
    let mg = nvu32(|v| nv!(nvmlDeviceGetMaxPcieLinkGeneration(d.handle, v)))?;
    let mw = nvu32(|v| nv!(nvmlDeviceGetMaxPcieLinkWidth(d.handle, v)))?;
    Ok((cg, cw, mg, mw))
}

/// The PCIe levels as amdgpu's `pp_dpm_pcie` lists them: each generation up to the maximum at the maximum width, in
/// transfers per second, the current one marked.
pub fn rsmi_dev_pci_bandwidth_get(dv_ind: u32, bandwidth: Option<&mut rsmi_pcie_bandwidth_t>) -> S {
    run(|| {
        let (d, b) = chk(dv_ind, bandwidth, |_| true)?;
        let (cg, _, mg, mw) = pcie_link(&d)?;
        let mut out = rsmi_pcie_bandwidth_t::default();
        let n = mg.clamp(1, 6);
        out.transfer_rate.num_supported = n;
        for g in 1..=n {
            out.transfer_rate.frequency[(g - 1) as usize] = u64::from(dev::pcie_gen_rate(g)) * 1_000_000;
            out.lanes[(g - 1) as usize] = mw;
        }
        out.transfer_rate.current = cg.clamp(1, n) - 1;
        *b = out;
        Ok(())
    })
}

pub fn rsmi_dev_pci_id_get(dv_ind: u32, bdfid: Option<&mut u64>) -> S {
    run(|| {
        let (d, b) = chk(dv_ind, bdfid, |_| true)?;
        *b = d.bdfid();
        Ok(())
    })
}

pub fn rsmi_topo_numa_affinity_get(dv_ind: u32, numa_node: Option<&mut i32>) -> S {
    run(|| {
        let (d, n) = chk(dv_ind, numa_node, |_| true)?;
        *n = d.numa_node();
        Ok(())
    })
}

/// Packets sent and received in the last second and the maximum payload size, as amdgpu's `pcie_bw`: NVML's
/// throughput (bytes over its 20 ms window) in packets of the device's maximum payload.
pub unsafe fn rsmi_dev_pci_throughput_get(dv_ind: u32, sent: *mut u64, received: *mut u64, max_pkt_sz: *mut u64) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        let mps = max_payload(&d);
        let tx = nvu32(|v| nv!(nvmlDeviceGetPcieThroughput(d.handle, 0, v)))?;
        let rx = nvu32(|v| nv!(nvmlDeviceGetPcieThroughput(d.handle, 1, v)))?;
        // SAFETY: each pointer is null or valid (the caller's).
        unsafe {
            if let Some(s) = sent.as_mut() {
                *s = u64::from(tx) * 1024 / mps;
            }
            if let Some(r) = received.as_mut() {
                *r = u64::from(rx) * 1024 / mps;
            }
            if let Some(m) = max_pkt_sz.as_mut() {
                *m = mps;
            }
        }
        Ok(())
    })
}

/// The PCIe maximum payload size of the device in bytes: 256 (`MaxPayload` of its PCIe capability is not readable
/// without root in a container; 256 is what NVIDIA and AMD GPUs set).
fn max_payload(_d: &Dev) -> u64 {
    256
}

pub fn rsmi_dev_pci_replay_counter_get(dv_ind: u32, counter: Option<&mut u64>) -> S {
    run(|| {
        let (d, c) = chk(dv_ind, counter, |_| true)?;
        *c = u64::from(nvu32(|v| nv!(nvmlDeviceGetPcieReplayCounter(d.handle, v)))?);
        Ok(())
    })
}

/// Restricting the PCIe levels: NVML cannot set the link speed.
pub fn rsmi_dev_pci_bandwidth_set(dv_ind: u32, _bw_bitmask: u64) -> S {
    run(|| {
        setter(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

// ---- Power ---------------------------------------------------------------------------------------------------

/// The power the board draws in microwatts (NVML averages it over a second).
pub fn power_uw(d: &Dev) -> Result<u64, S> {
    Ok(u64::from(nvu32(|v| nv!(nvmlDeviceGetPowerUsage(d.handle, v)))?) * 1000)
}

pub fn rsmi_dev_power_ave_get(dv_ind: u32, sensor_ind: u32, power: Option<&mut u64>) -> S {
    run(|| {
        let (d, p) = chk(dv_ind, power, |_| sensor_ind == 0)?;
        if sensor_ind != 0 {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        *p = power_uw(&d)?;
        Ok(())
    })
}

pub fn rsmi_dev_current_socket_power_get(dv_ind: u32, socket_power: Option<&mut u64>) -> S {
    run(|| {
        let (d, p) = chk(dv_ind, socket_power, |_| true)?;
        *p = power_uw(&d)?;
        Ok(())
    })
}

pub fn rsmi_dev_power_get(dv_ind: u32, power: Option<&mut u64>, type_: Option<&mut RSMI_POWER_TYPE::Type>) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        let (Some(p), Some(t)) = (power, type_) else { return Err(RSMI_STATUS_INVALID_ARGS) };
        *p = power_uw(&d)?;
        *t = RSMI_POWER_TYPE::RSMI_CURRENT_POWER;
        Ok(())
    })
}

/// The energy counter's resolution in microjoules (`kEnergyCounterResolution` of `rocm_smi.cc`).
pub const ENERGY_RESOLUTION: f32 = 15.3;

/// NVML's energy since the driver loaded, in counter units of [`ENERGY_RESOLUTION`] microjoules.
pub fn energy_count(d: &Dev) -> Result<u64, S> {
    let mut mj = 0u64;
    nv!(nvmlDeviceGetTotalEnergyConsumption(d.handle, &mut mj)).map_err(status)?;
    Ok((mj as f64 * 1000.0 / f64::from(ENERGY_RESOLUTION)) as u64)
}

pub fn rsmi_dev_energy_count_get(
    dv_ind: u32,
    power: Option<&mut u64>,
    counter_resolution: Option<&mut f32>,
    timestamp: Option<&mut u64>,
) -> S {
    run(|| {
        let (d, p) = chk(dv_ind, power, |_| true)?;
        *p = energy_count(&d)?;
        if let Some(r) = counter_resolution {
            *r = ENERGY_RESOLUTION;
        }
        if let Some(t) = timestamp {
            *t = dev::now_ns();
        }
        Ok(())
    })
}

pub fn rsmi_dev_power_cap_get(dv_ind: u32, sensor_ind: u32, cap: Option<&mut u64>) -> S {
    run(|| {
        let (d, c) = chk(dv_ind, cap, |_| sensor_ind == 0)?;
        if sensor_ind != 0 {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        *c = u64::from(nvu32(|v| nv!(nvmlDeviceGetPowerManagementLimit(d.handle, v)))?) * 1000;
        Ok(())
    })
}

pub fn rsmi_dev_power_cap_default_get(dv_ind: u32, default_cap: Option<&mut u64>) -> S {
    run(|| {
        let (d, c) = chk(dv_ind, default_cap, |_| true)?;
        *c = u64::from(nvu32(|v| nv!(nvmlDeviceGetPowerManagementDefaultLimit(d.handle, v)))?) * 1000;
        Ok(())
    })
}

/// The power cap's range in microwatts.
pub fn power_cap_range(d: &Dev) -> Result<(u64, u64), S> {
    let (mut min, mut max) = (0, 0);
    nv!(nvmlDeviceGetPowerManagementLimitConstraints(d.handle, &mut min, &mut max)).map_err(status)?;
    Ok((u64::from(min) * 1000, u64::from(max) * 1000))
}

pub fn rsmi_dev_power_cap_range_get(dv_ind: u32, sensor_ind: u32, max: Option<&mut u64>, min: Option<&mut u64>) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        let (Some(max), Some(min)) = (max, min) else { return Err(RSMI_STATUS_INVALID_ARGS) };
        if sensor_ind != 0 {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        (*min, *max) = power_cap_range(&d)?;
        Ok(())
    })
}

/// Sets the power cap in microwatts; outside the range is `RSMI_STATUS_INVALID_ARGS`, as ROCm SMI checks it.
pub fn rsmi_dev_power_cap_set(dv_ind: u32, sensor_ind: u32, cap: u64) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        if sensor_ind != 0 {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        let (min, max) = power_cap_range(&d)?;
        if cap < min || cap > max {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        nv!(nvmlDeviceSetPowerManagementLimit(d.handle, (cap / 1000) as c_uint)).map_err(status)
    })
}

/// Power profiles (`pp_power_profile_mode`): NVML has none.
pub fn rsmi_dev_power_profile_set(dv_ind: u32, _reserved: u32, _profile: rsmi_power_profile_preset_masks_t::Type) -> S {
    run(|| {
        setter(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_power_profile_presets_get(
    dv_ind: u32,
    _sensor_ind: u32,
    status_: Option<&mut rsmi_power_profile_status_t>,
) -> S {
    run(|| {
        chk(dv_ind, status_, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

// ---- Memory --------------------------------------------------------------------------------------------------

/// (total, used) bytes of a memory type: VRAM is the GPU's memory, visible VRAM the part the CPU maps (BAR1). GTT,
/// system memory the GPU maps through amdgpu's translation table, has no NVML counterpart.
pub fn memory(d: &Dev, mem_type: rsmi_memory_type_t::Type) -> Result<(u64, u64), S> {
    match mem_type {
        rsmi_memory_type_t::RSMI_MEM_TYPE_VRAM => {
            let mut m = nvml::Memory::default();
            nv!(nvmlDeviceGetMemoryInfo(d.handle, &mut m)).map_err(status)?;
            Ok((m.total, m.used))
        }
        rsmi_memory_type_t::RSMI_MEM_TYPE_VIS_VRAM => {
            let mut m = nvml::Bar1Memory::default();
            nv!(nvmlDeviceGetBAR1MemoryInfo(d.handle, &mut m)).map_err(status)?;
            Ok((m.total, m.used))
        }
        rsmi_memory_type_t::RSMI_MEM_TYPE_GTT => Err(RSMI_STATUS_NOT_SUPPORTED),
        _ => Err(RSMI_STATUS_INVALID_ARGS),
    }
}

pub fn rsmi_dev_memory_total_get(dv_ind: u32, mem_type: rsmi_memory_type_t::Type, total: Option<&mut u64>) -> S {
    run(|| {
        let (d, t) = chk(dv_ind, total, |_| mem_type != rsmi_memory_type_t::RSMI_MEM_TYPE_GTT)?;
        *t = memory(&d, mem_type)?.0;
        Ok(())
    })
}

pub fn rsmi_dev_memory_usage_get(dv_ind: u32, mem_type: rsmi_memory_type_t::Type, used: Option<&mut u64>) -> S {
    run(|| {
        let (d, u) = chk(dv_ind, used, |_| mem_type != rsmi_memory_type_t::RSMI_MEM_TYPE_GTT)?;
        *u = memory(&d, mem_type)?.1;
        Ok(())
    })
}

pub fn utilization(d: &Dev) -> Result<nvml::Utilization, S> {
    let mut u = nvml::Utilization::default();
    nv!(nvmlDeviceGetUtilizationRates(d.handle, &mut u)).map_err(status)?;
    Ok(u)
}

pub fn rsmi_dev_memory_busy_percent_get(dv_ind: u32, busy_percent: Option<&mut u32>) -> S {
    run(|| {
        let (d, b) = chk(dv_ind, busy_percent, |_| true)?;
        *b = utilization(&d)?.memory;
        Ok(())
    })
}

/// The pages the driver retired (NVML's retired pages, for single-bit and double-bit errors), as reserved 4 KiB
/// pages.
pub fn retired_pages(d: &Dev) -> Result<Vec<u64>, S> {
    let mut all = Vec::new();
    for cause in 0..2 {
        let mut n: c_uint = 0;
        match nv!(nvmlDeviceGetRetiredPages(d.handle, cause, &mut n, std::ptr::null_mut())) {
            Ok(()) | Err(nvml::ERROR_INSUFFICIENT_SIZE) => {}
            Err(e) => return Err(status(e)),
        }
        let mut pages = vec![0u64; n as usize];
        if n > 0 {
            nv!(nvmlDeviceGetRetiredPages(d.handle, cause, &mut n, pages.as_mut_ptr())).map_err(status)?;
            pages.truncate(n as usize);
        }
        all.extend(pages);
    }
    Ok(all)
}

pub unsafe fn rsmi_dev_memory_reserved_pages_get(
    dv_ind: u32,
    num_pages: *mut u32,
    records: *mut rsmi_retired_page_record_t,
) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        // SAFETY: the caller's.
        let n = unsafe { num_pages.as_mut() }.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        let pages = retired_pages(&d)?;
        if records.is_null() {
            *n = pages.len() as u32;
            return Ok(());
        }
        let count = (*n as usize).min(pages.len());
        for (i, p) in pages.iter().take(count).enumerate() {
            // SAFETY: `records` holds `*n` records.
            unsafe {
                *records.add(i) = rsmi_retired_page_record_t {
                    page_address: *p << 12,
                    page_size: 4096,
                    status: rsmi_memory_page_status_t::RSMI_MEM_PAGE_STATUS_RESERVED,
                }
            };
        }
        *n = count as u32;
        if count < pages.len() { Err(RSMI_STATUS_INSUFFICIENT_SIZE) } else { Ok(()) }
    })
}

// ---- Fans, temperatures, voltages ----------------------------------------------------------------------------

fn fans(d: &Dev) -> u32 {
    nvu32(|v| nv!(nvmlDeviceGetNumFans(d.handle, v))).unwrap_or(0)
}

pub fn rsmi_dev_fan_rpms_get(dv_ind: u32, sensor_ind: u32, speed: Option<&mut i64>) -> S {
    run(|| {
        let (d, s) = chk(dv_ind, speed, |d| sensor_ind < fans(d))?;
        if sensor_ind >= fans(&d) {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        let mut info = nvml::FanSpeedInfo { version: (12 | (1 << 24)) as c_uint, fan: sensor_ind, speed: 0 };
        nv!(nvmlDeviceGetFanSpeedRPM(d.handle, &mut info)).map_err(status)?;
        *s = i64::from(info.speed);
        Ok(())
    })
}

/// The fan's speed relative to [`RSMI_MAX_FAN_SPEED`] (NVML's percentage scaled).
pub fn rsmi_dev_fan_speed_get(dv_ind: u32, sensor_ind: u32, speed: Option<&mut i64>) -> S {
    run(|| {
        let (d, s) = chk(dv_ind, speed, |d| sensor_ind < fans(d))?;
        if sensor_ind >= fans(&d) {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        let pct = nvu32(|v| nv!(nvmlDeviceGetFanSpeed_v2(d.handle, sensor_ind, v)))?;
        *s = i64::from(pct) * i64::from(RSMI_MAX_FAN_SPEED) / 100;
        Ok(())
    })
}

pub fn rsmi_dev_fan_speed_max_get(dv_ind: u32, sensor_ind: u32, max_speed: Option<&mut u64>) -> S {
    run(|| {
        let (d, m) = chk(dv_ind, max_speed, |d| sensor_ind < fans(d))?;
        if sensor_ind >= fans(&d) {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        *m = u64::from(RSMI_MAX_FAN_SPEED);
        Ok(())
    })
}

pub fn rsmi_dev_fan_reset(dv_ind: u32, sensor_ind: u32) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        if sensor_ind >= fans(&d) {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        nv!(nvmlDeviceSetDefaultFanSpeed_v2(d.handle, sensor_ind)).map_err(status)
    })
}

pub fn rsmi_dev_fan_speed_set(dv_ind: u32, sensor_ind: u32, speed: u64) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        if speed > u64::from(RSMI_MAX_FAN_SPEED) {
            return Err(RSMI_STATUS_INPUT_OUT_OF_BOUNDS);
        }
        if sensor_ind >= fans(&d) {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        let pct = (speed * 100 / u64::from(RSMI_MAX_FAN_SPEED)) as c_uint;
        nv!(nvmlDeviceSetFanSpeed_v2(d.handle, sensor_ind, pct)).map_err(status)
    })
}

/// A temperature in millidegrees Celsius. The GPU's die sensor is the junction (hotspot) one; the memory sensor is
/// NVML's memory temperature where the GPU has one. Edge and HBM sensors are absent, as edge is on MI300-class
/// GPUs.
pub fn temperature(d: &Dev, sensor: u32, metric: rsmi_temperature_metric_t::Type) -> Result<i64, S> {
    use rsmi_temperature_metric_t::*;
    use rsmi_temperature_type_t::*;
    let celsius = match (sensor, metric) {
        (RSMI_TEMP_TYPE_JUNCTION, RSMI_TEMP_CURRENT) => nvu32(|v| nv!(nvmlDeviceGetTemperature(d.handle, 0, v)))?,
        (RSMI_TEMP_TYPE_JUNCTION, RSMI_TEMP_CRITICAL) => threshold(d, nvml::TEMP_THRESHOLD_SLOWDOWN)?,
        (RSMI_TEMP_TYPE_JUNCTION, RSMI_TEMP_EMERGENCY) => threshold(d, nvml::TEMP_THRESHOLD_SHUTDOWN)?,
        (RSMI_TEMP_TYPE_JUNCTION, RSMI_TEMP_MAX) => threshold(d, nvml::TEMP_THRESHOLD_GPU_MAX)?,
        (RSMI_TEMP_TYPE_MEMORY, RSMI_TEMP_CURRENT) => memory_temperature(d)?,
        (RSMI_TEMP_TYPE_MEMORY, RSMI_TEMP_MAX) => threshold(d, nvml::TEMP_THRESHOLD_MEM_MAX)?,
        _ => return Err(RSMI_STATUS_NOT_SUPPORTED),
    };
    Ok(i64::from(celsius) * 1000)
}

fn threshold(d: &Dev, t: c_uint) -> Result<u32, S> {
    nvu32(|v| nv!(nvmlDeviceGetTemperatureThreshold(d.handle, t, v)))
}

fn memory_temperature(d: &Dev) -> Result<u32, S> {
    let mut f = nvml::FieldValue { field_id: nvml::FI_DEV_MEMORY_TEMP, ..Default::default() };
    nv!(nvmlDeviceGetFieldValues(d.handle, 1, &mut f)).map_err(status)?;
    if f.nvml_return != nvml::SUCCESS || f.value == 0 {
        return Err(RSMI_STATUS_NOT_SUPPORTED);
    }
    Ok(f.value as u32)
}

pub fn rsmi_dev_temp_metric_get(
    dv_ind: u32,
    sensor_type: u32,
    metric: rsmi_temperature_metric_t::Type,
    temperature_: Option<&mut i64>,
) -> S {
    run(|| {
        let (d, t) = chk(dv_ind, temperature_, |d| temperature(d, sensor_type, metric).is_ok())?;
        *t = temperature(&d, sensor_type, metric)?;
        Ok(())
    })
}

/// Voltages (`in0_input`): NVML reports none.
pub fn rsmi_dev_volt_metric_get(
    dv_ind: u32,
    _sensor_type: rsmi_voltage_type_t::Type,
    _metric: rsmi_voltage_metric_t::Type,
    voltage: Option<&mut i64>,
) -> S {
    run(|| {
        chk(dv_ind, voltage, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

// ---- Utilization ---------------------------------------------------------------------------------------------

pub fn rsmi_dev_busy_percent_get(dv_ind: u32, busy_percent: Option<&mut u32>) -> S {
    run(|| {
        let (d, b) = chk(dv_ind, busy_percent, |_| true)?;
        *b = utilization(&d)?.gpu;
        Ok(())
    })
}

pub unsafe fn rsmi_utilization_count_get(
    dv_ind: u32,
    utilization_counters: *mut rsmi_utilization_counter_t,
    count: u32,
    timestamp: *mut u64,
) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        if utilization_counters.is_null() || count == 0 || timestamp.is_null() {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        let m = metrics::rsmi(&d)?;
        for i in 0..count as usize {
            // SAFETY: the caller passes `count` counters.
            let c = unsafe { &mut *utilization_counters.add(i) };
            c.value = match c.type_ {
                RSMI_UTILIZATION_COUNTER_TYPE::RSMI_COARSE_GRAIN_GFX_ACTIVITY => u64::from(m.gfx_activity_acc),
                RSMI_UTILIZATION_COUNTER_TYPE::RSMI_COARSE_GRAIN_MEM_ACTIVITY => u64::from(m.mem_activity_acc),
                _ => return Err(RSMI_STATUS_INVALID_ARGS),
            };
        }
        // SAFETY: checked above.
        unsafe { *timestamp = m.system_clock_counter };
        Ok(())
    })
}

pub fn rsmi_dev_activity_metric_get(
    dv_ind: u32,
    activity_metric_type: rsmi_activity_metric_t::Type,
    activity_metric_counter: Option<&mut rsmi_activity_metric_counter_t>,
) -> S {
    run(|| {
        let (d, c) = chk(dv_ind, activity_metric_counter, |_| true)?;
        let m = metrics::rsmi(&d)?;
        if activity_metric_type & rsmi_activity_metric_t::RSMI_ACTIVITY_GFX != 0 {
            c.average_gfx_activity = m.average_gfx_activity;
        }
        if activity_metric_type & rsmi_activity_metric_t::RSMI_ACTIVITY_UMC != 0 {
            c.average_umc_activity = m.average_umc_activity;
        }
        if activity_metric_type & rsmi_activity_metric_t::RSMI_ACTIVITY_MM != 0 {
            c.average_mm_activity = m.average_mm_activity;
        }
        Ok(())
    })
}

pub fn rsmi_dev_activity_avg_mm_get(dv_ind: u32, avg_activity: Option<&mut u16>) -> S {
    run(|| {
        let (d, a) = chk(dv_ind, avg_activity, |_| true)?;
        *a = metrics::rsmi(&d)?.average_mm_activity;
        Ok(())
    })
}

// ---- Clocks and performance levels ---------------------------------------------------------------------------

/// The performance level: manual while NVML reports clocks locked by an application or administrator, which the
/// clock setters below do; automatic otherwise.
pub fn rsmi_dev_perf_level_get(dv_ind: u32, perf: Option<&mut rsmi_dev_perf_level_t::Type>) -> S {
    run(|| {
        let (d, p) = chk(dv_ind, perf, |_| true)?;
        let mut reasons = 0u64;
        nv!(nvmlDeviceGetCurrentClocksEventReasons(d.handle, &mut reasons)).map_err(status)?;
        // nvmlClocksEventReasonApplicationsClocksSetting.
        *p = if reasons & 0x2 != 0 {
            rsmi_dev_perf_level_t::RSMI_DEV_PERF_LEVEL_MANUAL
        } else {
            rsmi_dev_perf_level_t::RSMI_DEV_PERF_LEVEL_AUTO
        };
        Ok(())
    })
}

/// Determinism mode locks the graphics clock's maximum at `clkvalue` MHz.
pub fn rsmi_perf_determinism_mode_set(dv_ind: u32, clkvalue: u64) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        let (min, max) = clock_range(&d, nvml::CLOCK_GRAPHICS)?;
        if clkvalue < u64::from(min) || clkvalue > u64::from(max) {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        nv!(nvmlDeviceSetGpuLockedClocks(d.handle, min, clkvalue as c_uint)).map_err(status)
    })
}

/// Overdrive (`pp_sclk_od`, `pp_mclk_od`): NVML's clock offsets are not percentages of the default clocks.
pub fn rsmi_dev_overdrive_level_get(dv_ind: u32, od: Option<&mut u32>) -> S {
    run(|| {
        chk(dv_ind, od, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_mem_overdrive_level_get(dv_ind: u32, od: Option<&mut u32>) -> S {
    rsmi_dev_overdrive_level_get(dv_ind, od)
}

/// The NVML clock of a ROCm SMI clock type: system (graphics) and memory clocks.
fn nvml_clock(clk_type: rsmi_clk_type_t::Type) -> Option<c_uint> {
    match clk_type {
        rsmi_clk_type_t::RSMI_CLK_TYPE_SYS => Some(nvml::CLOCK_GRAPHICS),
        rsmi_clk_type_t::RSMI_CLK_TYPE_MEM => Some(nvml::CLOCK_MEM),
        _ => None,
    }
}

/// The lowest and highest clock the GPU supports, in MHz.
pub fn clock_range(d: &Dev, clock: c_uint) -> Result<(u32, u32), S> {
    let levels = clock_levels(d, clock)?;
    Ok((*levels.first().ok_or(RSMI_STATUS_NOT_SUPPORTED)?, *levels.last().ok_or(RSMI_STATUS_NOT_SUPPORTED)?))
}

/// The clock levels in MHz, ascending: the supported memory clocks, or the graphics clocks supported at the highest
/// memory clock.
pub fn clock_levels(d: &Dev, clock: c_uint) -> Result<Vec<u32>, S> {
    let mut mem = vec![0u32; 64];
    let mut n = mem.len() as c_uint;
    nv!(nvmlDeviceGetSupportedMemoryClocks(d.handle, &mut n, mem.as_mut_ptr())).map_err(status)?;
    mem.truncate(n as usize);
    let mut levels = if clock == nvml::CLOCK_MEM {
        mem
    } else {
        let top = mem.iter().copied().max().ok_or(RSMI_STATUS_NOT_SUPPORTED)?;
        let mut g = vec![0u32; 512];
        let mut n = g.len() as c_uint;
        nv!(nvmlDeviceGetSupportedGraphicsClocks(d.handle, top, &mut n, g.as_mut_ptr())).map_err(status)?;
        g.truncate(n as usize);
        g
    };
    levels.sort_unstable();
    levels.dedup();
    Ok(levels)
}

/// The DPM levels ROCm SMI lists for a clock (`pp_dpm_sclk`, `pp_dpm_mclk`), in Hz with the current one marked:
/// MI300-class GPUs list three for the graphics clock (lowest, current, highest); the memory clock lists NVML's
/// supported clocks (at most [`RSMI_MAX_NUM_FREQUENCIES`]).
pub fn frequencies(d: &Dev, clk_type: rsmi_clk_type_t::Type) -> Result<rsmi_frequencies_t, S> {
    let clock = nvml_clock(clk_type).ok_or(RSMI_STATUS_NOT_SUPPORTED)?;
    let levels = clock_levels(d, clock)?;
    let current = nvu32(|v| nv!(nvmlDeviceGetClockInfo(d.handle, clock, v)))?;
    let mut list: Vec<u32> = if clock == nvml::CLOCK_GRAPHICS {
        let (lo, hi) = (levels[0], *levels.last().unwrap());
        let mut l = vec![lo, current.clamp(lo, hi), hi];
        l.dedup();
        l
    } else {
        levels
    };
    list.truncate(RSMI_MAX_NUM_FREQUENCIES as usize);
    let mut f = rsmi_frequencies_t { has_deep_sleep: false, num_supported: list.len() as u32, ..Default::default() };
    for (i, mhz) in list.iter().enumerate() {
        f.frequency[i] = u64::from(*mhz) * 1_000_000;
    }
    f.current = list.iter().enumerate().min_by_key(|(_, m)| m.abs_diff(current)).map_or(0, |(i, _)| i as u32);
    Ok(f)
}

pub fn rsmi_dev_gpu_clk_freq_get(
    dv_ind: u32,
    clk_type: rsmi_clk_type_t::Type,
    f: Option<&mut rsmi_frequencies_t>,
) -> S {
    run(|| {
        let (d, f) = chk(dv_ind, f, |_| nvml_clock(clk_type).is_some())?;
        *f = frequencies(&d, clk_type)?;
        Ok(())
    })
}

/// A GPU reset: NVML has no reset.
pub fn rsmi_dev_gpu_reset(dv_ind: u32) -> S {
    run(|| {
        setter(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

/// Overdrive voltage curves (`pp_od_clk_voltage`): NVML has none.
pub fn rsmi_dev_od_volt_info_get(dv_ind: u32, odv: Option<&mut rsmi_od_volt_freq_data_t>) -> S {
    run(|| {
        chk(dv_ind, odv, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_gpu_metrics_info_get(dv_ind: u32, pgpu_metrics: Option<&mut rsmi_gpu_metrics_t>) -> S {
    run(|| {
        let (d, m) = chk(dv_ind, pgpu_metrics, |_| true)?;
        *m = metrics::rsmi(&d)?;
        Ok(())
    })
}

/// Locks clock `clk_type` between `min` and `max` MHz.
fn lock_clocks(d: &Dev, clk_type: rsmi_clk_type_t::Type, min: u64, max: u64) -> Result<(), S> {
    let clock = nvml_clock(clk_type).ok_or(RSMI_STATUS_NOT_SUPPORTED)?;
    if min > max {
        return Err(RSMI_STATUS_INVALID_ARGS);
    }
    let (lo, hi) = clock_range(d, clock)?;
    if min < u64::from(lo) || max > u64::from(hi) {
        return Err(RSMI_STATUS_INVALID_ARGS);
    }
    let (min, max) = (min as c_uint, max as c_uint);
    if clock == nvml::CLOCK_MEM {
        nv!(nvmlDeviceSetMemoryLockedClocks(d.handle, min, max)).map_err(status)
    } else {
        nv!(nvmlDeviceSetGpuLockedClocks(d.handle, min, max)).map_err(status)
    }
}

pub fn rsmi_dev_clk_range_set(dv_ind: u32, minclkvalue: u64, maxclkvalue: u64, clk_type: rsmi_clk_type_t::Type) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        lock_clocks(&d, clk_type, minclkvalue, maxclkvalue)
    })
}

/// Sets one end of a clock's range, the other end the clock's own limit.
pub fn rsmi_dev_clk_extremum_set(
    dv_ind: u32,
    level: rsmi_freq_ind_t::Type,
    clkvalue: u64,
    clk_type: rsmi_clk_type_t::Type,
) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        let clock = nvml_clock(clk_type).ok_or(RSMI_STATUS_NOT_SUPPORTED)?;
        let (lo, hi) = clock_range(&d, clock)?;
        match level {
            rsmi_freq_ind_t::RSMI_FREQ_IND_MIN => lock_clocks(&d, clk_type, clkvalue, u64::from(hi)),
            rsmi_freq_ind_t::RSMI_FREQ_IND_MAX => lock_clocks(&d, clk_type, u64::from(lo), clkvalue),
            _ => Err(RSMI_STATUS_INVALID_ARGS),
        }
    })
}

pub fn rsmi_dev_od_clk_info_set(
    dv_ind: u32,
    level: rsmi_freq_ind_t::Type,
    clkvalue: u64,
    clk_type: rsmi_clk_type_t::Type,
) -> S {
    rsmi_dev_clk_extremum_set(dv_ind, level, clkvalue, clk_type)
}

pub fn rsmi_dev_od_volt_info_set(dv_ind: u32, _vpoint: u32, _clkvalue: u64, _voltvalue: u64) -> S {
    run(|| {
        setter(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub unsafe fn rsmi_dev_od_volt_curve_regions_get(
    dv_ind: u32,
    num_regions: *mut u32,
    buffer: *mut rsmi_freq_volt_region_t,
) -> S {
    run(|| {
        dev(dv_ind)?;
        if num_regions.is_null() || buffer.is_null() {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

/// Sets the performance level: automatic unlocks the clocks, the stable and peak levels lock the graphics clock
/// at its lowest, highest or a middle level, as amdgpu's `power_dpm_force_performance_level` pins it.
fn set_perf_level(dv_ind: u32, perf_lvl: rsmi_dev_perf_level_t::Type) -> S {
    use rsmi_dev_perf_level_t::*;
    run(|| {
        let d = setter(dv_ind)?;
        if perf_lvl > RSMI_DEV_PERF_LEVEL_LAST {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        let g = clock_levels(&d, nvml::CLOCK_GRAPHICS)?;
        let (lo, hi) = (g[0], *g.last().unwrap());
        match perf_lvl {
            RSMI_DEV_PERF_LEVEL_AUTO => {
                nv!(nvmlDeviceResetGpuLockedClocks(d.handle)).map_err(status)?;
                nv!(nvmlDeviceResetMemoryLockedClocks(d.handle)).map_err(status)
            }
            RSMI_DEV_PERF_LEVEL_LOW | RSMI_DEV_PERF_LEVEL_STABLE_MIN_SCLK => {
                nv!(nvmlDeviceSetGpuLockedClocks(d.handle, lo, lo)).map_err(status)
            }
            RSMI_DEV_PERF_LEVEL_HIGH | RSMI_DEV_PERF_LEVEL_STABLE_PEAK => {
                nv!(nvmlDeviceSetGpuLockedClocks(d.handle, hi, hi)).map_err(status)
            }
            RSMI_DEV_PERF_LEVEL_STABLE_STD => {
                let mid = g[g.len() / 2];
                nv!(nvmlDeviceSetGpuLockedClocks(d.handle, mid, mid)).map_err(status)
            }
            RSMI_DEV_PERF_LEVEL_STABLE_MIN_MCLK => {
                let m = clock_levels(&d, nvml::CLOCK_MEM)?;
                nv!(nvmlDeviceSetMemoryLockedClocks(d.handle, m[0], m[0])).map_err(status)
            }
            // Manual and determinism are entered by the clock setters.
            _ => Ok(()),
        }
    })
}

pub fn rsmi_dev_perf_level_set(dv_ind: u32, perf_lvl: rsmi_dev_perf_level_t::Type) -> S {
    set_perf_level(dv_ind, perf_lvl)
}

pub fn rsmi_dev_perf_level_set_v1(dv_ind: u32, perf_lvl: rsmi_dev_perf_level_t::Type) -> S {
    set_perf_level(dv_ind, perf_lvl)
}

pub fn rsmi_dev_overdrive_level_set(dv_ind: u32, od: u32) -> S {
    run(|| {
        setter(dv_ind)?;
        if od > 20 {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_overdrive_level_set_v1(dv_ind: u32, od: u32) -> S {
    rsmi_dev_overdrive_level_set(dv_ind, od)
}

/// Restricts a clock to the levels `freq_bitmask` selects (of [`frequencies`]).
pub fn rsmi_dev_gpu_clk_freq_set(dv_ind: u32, clk_type: rsmi_clk_type_t::Type, freq_bitmask: u64) -> S {
    run(|| {
        let d = setter(dv_ind)?;
        let f = frequencies(&d, clk_type)?;
        let chosen: Vec<u64> = (0..f.num_supported as usize)
            .filter(|i| freq_bitmask & (1 << i) != 0)
            .map(|i| f.frequency[i] / 1_000_000)
            .collect();
        let (Some(min), Some(max)) = (chosen.iter().min(), chosen.iter().max()) else {
            return Err(RSMI_STATUS_INVALID_ARGS);
        };
        lock_clocks(&d, clk_type, *min, *max)
    })
}

// ---- Versions ------------------------------------------------------------------------------------------------

pub fn rsmi_version_get(version: Option<&mut rsmi_version_t>) -> S {
    let Some(v) = version else { return RSMI_STATUS_INVALID_ARGS };
    *v = rsmi_version_t { major: VERSION.0, minor: VERSION.1, patch: VERSION.2, build: c"0".as_ptr() };
    RSMI_STATUS_SUCCESS
}

/// The GPU driver's version: the loaded NVIDIA kernel module's (`/sys/module/nvidia/version`), as ROCm SMI reads
/// amdgpu's, and the kernel's release where there is none.
pub fn driver_version() -> String {
    std::fs::read_to_string("/sys/module/nvidia/version").map(|s| s.trim().to_string()).unwrap_or_else(|_| {
        std::fs::read_to_string("/proc/sys/kernel/osrelease").map(|s| s.trim().to_string()).unwrap_or_default()
    })
}

pub unsafe fn rsmi_version_str_get(component: rsmi_sw_component_t::Type, ver_str: *mut c_char, len: u32) -> S {
    run(|| {
        if ver_str.is_null() || len == 0 || component != rsmi_sw_component_t::RSMI_SW_COMP_DRIVER {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        // SAFETY: the caller's buffer of that length.
        unsafe { copy_str(ver_str, len as usize, &driver_version()) }
    })
}

pub unsafe fn rsmi_dev_vbios_version_get(dv_ind: u32, vbios: *mut c_char, len: u32) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        if vbios.is_null() || len == 0 {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        let v = nvml::string(|b, n| nv!(nvmlDeviceGetVbiosVersion(d.handle, b, n))).map_err(status)?;
        // SAFETY: the caller's buffer of that length.
        unsafe { copy_str(vbios, len as usize, &v) }
    })
}

/// Firmware versions of the GPU's engines (`fw_version/*_fw_version`): NVIDIA's firmware has no AMD blocks.
pub fn rsmi_dev_firmware_version_get(dv_ind: u32, _block: rsmi_fw_block_t::Type, fw_version: Option<&mut u64>) -> S {
    run(|| {
        chk(dv_ind, fw_version, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

/// The graphics version: the profile's `gfx` name read as hexadecimal digits, as ROCm SMI parses the KFD's
/// (gfx950: 0x950).
pub fn gfx_version() -> u64 {
    u64::from_str_radix(dev::profile().name.trim_start_matches("gfx"), 16).unwrap_or(u64::MAX)
}

pub fn rsmi_dev_target_graphics_version_get(dv_ind: u32, gfx_version_: Option<&mut u64>) -> S {
    run(|| {
        let g = gfx_version_.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        *g = u64::MAX;
        dev(dv_ind).map_err(|_| RSMI_STATUS_NOT_SUPPORTED)?;
        *g = gfx_version();
        Ok(())
    })
}

// ---- ECC -----------------------------------------------------------------------------------------------------

/// Whether ECC is on (NVML's current mode).
pub fn ecc_enabled(d: &Dev) -> Result<bool, S> {
    let (mut cur, mut pending) = (0, 0);
    nv!(nvmlDeviceGetEccMode(d.handle, &mut cur, &mut pending)).map_err(status)?;
    Ok(cur != 0)
}

/// ECC counts of a block: NVML counts the memory's (UMC) errors, volatile ones as amdgpu's since boot.
pub fn ecc_count(d: &Dev, block: rsmi_gpu_block_t::Type) -> Result<rsmi_error_count_t, S> {
    if block != rsmi_gpu_block_t::RSMI_GPU_BLOCK_UMC {
        return Err(RSMI_STATUS_NOT_SUPPORTED);
    }
    let (mut ce, mut ue) = (0u64, 0u64);
    nv!(nvmlDeviceGetTotalEccErrors(d.handle, 0, 0, &mut ce)).map_err(status)?;
    nv!(nvmlDeviceGetTotalEccErrors(d.handle, 1, 0, &mut ue)).map_err(status)?;
    Ok(rsmi_error_count_t { correctable_err: ce, uncorrectable_err: ue })
}

pub fn rsmi_dev_ecc_count_get(dv_ind: u32, block: rsmi_gpu_block_t::Type, ec: Option<&mut rsmi_error_count_t>) -> S {
    run(|| {
        let (d, ec) = chk(dv_ind, ec, |d| ecc_count(d, block).is_ok())?;
        *ec = ecc_count(&d, block)?;
        Ok(())
    })
}

pub fn rsmi_dev_ecc_enabled_get(dv_ind: u32, enabled_blocks: Option<&mut u64>) -> S {
    run(|| {
        let (d, e) = chk(dv_ind, enabled_blocks, |_| true)?;
        *e = if ecc_enabled(&d)? { rsmi_gpu_block_t::RSMI_GPU_BLOCK_UMC } else { 0 };
        Ok(())
    })
}

pub fn rsmi_dev_ecc_status_get(
    dv_ind: u32,
    block: rsmi_gpu_block_t::Type,
    state_: Option<&mut rsmi_ras_err_state_t::Type>,
) -> S {
    run(|| {
        let (d, s) = chk(dv_ind, state_, |_| true)?;
        let on = block == rsmi_gpu_block_t::RSMI_GPU_BLOCK_UMC && ecc_enabled(&d)?;
        *s = if on {
            rsmi_ras_err_state_t::RSMI_RAS_ERR_STATE_ENABLED
        } else {
            rsmi_ras_err_state_t::RSMI_RAS_ERR_STATE_DISABLED
        };
        Ok(())
    })
}

// ---- Status strings ------------------------------------------------------------------------------------------

/// `rsmi_status_string`'s strings (`rocm_smi.cc`).
pub fn status_str(s: S) -> Option<&'static std::ffi::CStr> {
    Some(match s {
        RSMI_STATUS_SUCCESS => c"RSMI_STATUS_SUCCESS: The function has been executed successfully.",
        RSMI_STATUS_INVALID_ARGS => c"RSMI_STATUS_INVALID_ARGS: The provided arguments do not meet the preconditions required for calling this function.",
        RSMI_STATUS_NOT_SUPPORTED => c"RSMI_STATUS_NOT_SUPPORTED: This function is not supported in the current environment.",
        RSMI_STATUS_FILE_ERROR => c"RSMI_STATUS_FILE_ERROR: There was an error in finding or opening a file or directory. The operation may not be supported by this Linux kernel version.",
        RSMI_STATUS_PERMISSION => c"RSMI_STATUS_PERMISSION: The user ID of the calling process does not have sufficient permission to execute a command.  Often this is fixed by running as root (sudo).",
        RSMI_STATUS_OUT_OF_RESOURCES => c"RSMI_STATUS_OUT_OF_RESOURCES: Unable to acquire memory or other resource",
        RSMI_STATUS_INTERNAL_EXCEPTION => c"RSMI_STATUS_INTERNAL_EXCEPTION: An internal exception was caught",
        RSMI_STATUS_INPUT_OUT_OF_BOUNDS => c"RSMI_STATUS_INPUT_OUT_OF_BOUNDS: The provided input is out of allowable or safe range",
        RSMI_STATUS_INIT_ERROR => c"RSMI_STATUS_INIT_ERROR: An error occurred during initialization, during monitor discovery or when when initializing internal data structures",
        RSMI_STATUS_NOT_YET_IMPLEMENTED => c"RSMI_STATUS_NOT_YET_IMPLEMENTED: The called function has not been implemented in this system for this device type",
        RSMI_STATUS_NOT_FOUND => c"RSMI_STATUS_NOT_FOUND: An item required to complete the call was not found",
        RSMI_STATUS_INSUFFICIENT_SIZE => c"RSMI_STATUS_INSUFFICIENT_SIZE: Not enough resources were available to fully execute the call",
        RSMI_STATUS_INTERRUPT => c"RSMI_STATUS_INTERRUPT: An interrupt occurred while executing the function",
        RSMI_STATUS_UNEXPECTED_SIZE => c"RSMI_STATUS_UNEXPECTED_SIZE: Data (usually from reading a file) was out of range from what was expected",
        RSMI_STATUS_NO_DATA => c"RSMI_STATUS_NO_DATA: No data was found (usually from reading a file) where data was expected",
        RSMI_STATUS_UNEXPECTED_DATA => c"RSMI_STATUS_UNEXPECTED_DATA: Data read (usually from a file) or provided to function is not what was expected",
        RSMI_STATUS_BUSY => c"RSMI_STATUS_BUSY: A resource or mutex could not be acquired because it is already being used",
        RSMI_STATUS_REFCOUNT_OVERFLOW => c"RSMI_STATUS_REFCOUNT_OVERFLOW: An internal reference counter exceeded INT32_MAX",
        RSMI_STATUS_SETTING_UNAVAILABLE => c"RSMI_STATUS_SETTING_UNAVAILABLE: Requested setting is unavailable for the current device",
        RSMI_STATUS_AMDGPU_RESTART_ERR => c"RSMI_STATUS_AMDGPU_RESTART_ERR: Could not successfully restart the amdgpu driver",
        RSMI_STATUS_DRM_ERROR => c"RSMI_STATUS_DRM_ERROR: An error occurred when calling libdrm",
        RSMI_STATUS_FAIL_LOAD_MODULE => c"RSMI_STATUS_FAIL_LOAD_MODULE: Failed to load the required module",
        RSMI_STATUS_FAIL_LOAD_SYMBOL => c"RSMI_STATUS_FAIL_LOAD_SYMBOL: Failed to load the required symbol",
        RSMI_STATUS_UNKNOWN_ERROR => c"RSMI_STATUS_UNKNOWN_ERROR: An unknown error prevented the call from completing successfully",
        _ => return None,
    })
}

pub fn rsmi_status_string(status_: S, status_string: Option<&mut *const c_char>) -> S {
    let Some(out) = status_string else { return RSMI_STATUS_INVALID_ARGS };
    match status_str(status_) {
        Some(s) => {
            *out = s.as_ptr();
            RSMI_STATUS_SUCCESS
        }
        None => {
            *out = c"RSMI_STATUS_UNKNOWN_ERROR: An unknown error occurred".as_ptr();
            RSMI_STATUS_UNKNOWN_ERROR
        }
    }
}

// ---- Performance counters ------------------------------------------------------------------------------------

/// XGMI performance counters (the `amdgpu_xgmi`/`amdgpu_df` perf events): a GPU without XGMI has none, so no group
/// is supported and no counter can be created; ROCm SMI checks the handle of the others first.
pub fn rsmi_dev_counter_group_supported(dv_ind: u32, _group: rsmi_event_group_t::Type) -> S {
    run(|| {
        dev(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_counter_create(
    dv_ind: u32,
    _type_: rsmi_event_type_t::Type,
    evnt_handle: Option<&mut rsmi_event_handle_t>,
) -> S {
    run(|| {
        dev(dv_ind)?;
        evnt_handle.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_counter_destroy(evnt_handle: rsmi_event_handle_t) -> S {
    if evnt_handle == 0 { RSMI_STATUS_INVALID_ARGS } else { RSMI_STATUS_NOT_SUPPORTED }
}

pub fn rsmi_counter_control(
    evt_handle: rsmi_event_handle_t,
    _cmd: rsmi_counter_command_t::Type,
    _cmd_args: *mut c_void,
) -> S {
    if evt_handle == 0 { RSMI_STATUS_INVALID_ARGS } else { RSMI_STATUS_NOT_SUPPORTED }
}

pub fn rsmi_counter_read(evt_handle: rsmi_event_handle_t, value: Option<&mut rsmi_counter_value_t>) -> S {
    if evt_handle == 0 || value.is_none() { RSMI_STATUS_INVALID_ARGS } else { RSMI_STATUS_NOT_SUPPORTED }
}

pub fn rsmi_counter_available_counters_get(
    dv_ind: u32,
    _grp: rsmi_event_group_t::Type,
    available: Option<&mut u32>,
) -> S {
    run(|| {
        chk(dv_ind, available, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

// ---- Processes -----------------------------------------------------------------------------------------------

/// A process using a GPU: its pid and the GPU memory it holds.
#[derive(Clone, Copy)]
pub struct Proc {
    pub pid: u32,
    pub vram: u64,
}

/// The processes with a compute or graphics context on `d` (NVML's lists, merged by pid).
pub fn processes(d: &Dev) -> Vec<Proc> {
    processes_checked(d).unwrap_or_default()
}

/// Like `processes`, but reports a failure if neither NVML process query could be read.
pub(crate) fn processes_checked(d: &Dev) -> Result<Vec<Proc>, S> {
    let mut out: Vec<Proc> = Vec::new();
    let mut any = false;
    let mut unavailable = RSMI_STATUS_NOT_SUPPORTED;
    for compute in [true, false] {
        let infos = match process_records(d, compute) {
            Ok(records) => {
                any = true;
                records
            }
            Err(e) => {
                if e != RSMI_STATUS_NOT_SUPPORTED {
                    unavailable = e;
                }
                continue;
            }
        };
        for p in infos {
            let mem = if p.used_gpu_memory == u64::MAX { 0 } else { p.used_gpu_memory };
            match out.iter_mut().find(|q| q.pid == p.pid) {
                Some(q) => q.vram = q.vram.saturating_add(mem),
                None => out.push(Proc { pid: p.pid, vram: mem }),
            }
        }
    }
    if any { Ok(out) } else { Err(unavailable) }
}

fn process_records(d: &Dev, compute: bool) -> Result<Vec<nvml::ProcessInfo>, S> {
    let mut infos = vec![nvml::ProcessInfo::default(); 256];
    // NVML may increase its required length if processes start between queries.
    for _ in 0..4 {
        let mut n = infos.len() as c_uint;
        let r = if compute {
            nv!(nvmlDeviceGetComputeRunningProcesses_v3(d.handle, &mut n, infos.as_mut_ptr()))
        } else {
            nv!(nvmlDeviceGetGraphicsRunningProcesses_v3(d.handle, &mut n, infos.as_mut_ptr()))
        };
        match r {
            Ok(()) => {
                infos.truncate(n as usize);
                return Ok(infos);
            }
            Err(nvml::ERROR_INSUFFICIENT_SIZE) if n as usize > infos.len() => {
                infos.try_reserve(n as usize - infos.len()).map_err(|_| RSMI_STATUS_OUT_OF_RESOURCES)?;
                infos.resize(n as usize, nvml::ProcessInfo::default());
            }
            Err(e) => return Err(status(e)),
        }
    }
    Err(RSMI_STATUS_INSUFFICIENT_SIZE)
}

fn process_info(pid: u32, vram: u64) -> rsmi_process_info_t {
    rsmi_process_info_t { process_id: pid, pasid: pid, vram_usage: vram, sdma_usage: 0, cu_occupancy: 0 }
}

/// Every process using a GPU, as the KFD lists them (`/sys/class/kfd/kfd/proc`).
fn all_processes() -> Vec<(u32, Vec<(u32, u64)>)> {
    let devs = state().devs.clone();
    let mut out: Vec<(u32, Vec<(u32, u64)>)> = Vec::new();
    for (i, d) in devs.iter().enumerate() {
        for p in processes(d) {
            match out.iter_mut().find(|(pid, _)| *pid == p.pid) {
                Some((_, gpus)) => gpus.push((i as u32, p.vram)),
                None => out.push((p.pid, vec![(i as u32, p.vram)])),
            }
        }
    }
    out
}

pub unsafe fn rsmi_compute_process_info_get(procs: *mut rsmi_process_info_t, num_items: *mut u32) -> S {
    // SAFETY: the caller's.
    let Some(n) = (unsafe { num_items.as_mut() }) else { return RSMI_STATUS_INVALID_ARGS };
    let all = all_processes();
    if procs.is_null() {
        *n = all.len() as u32;
        return RSMI_STATUS_SUCCESS;
    }
    let count = (*n as usize).min(all.len());
    for (i, (pid, gpus)) in all.iter().take(count).enumerate() {
        // SAFETY: `procs` holds `*n` entries.
        unsafe { *procs.add(i) = process_info(*pid, gpus.iter().map(|g| g.1).sum()) };
    }
    *n = count as u32;
    if count < all.len() { RSMI_STATUS_INSUFFICIENT_SIZE } else { RSMI_STATUS_SUCCESS }
}

pub fn rsmi_compute_process_info_by_pid_get(pid: u32, proc_: Option<&mut rsmi_process_info_t>) -> S {
    let Some(p) = proc_ else { return RSMI_STATUS_INVALID_ARGS };
    match all_processes().into_iter().find(|(q, _)| *q == pid) {
        Some((pid, gpus)) => {
            *p = process_info(pid, gpus.iter().map(|g| g.1).sum());
            RSMI_STATUS_SUCCESS
        }
        None => RSMI_STATUS_NOT_FOUND,
    }
}

pub unsafe fn rsmi_compute_process_gpus_get(pid: u32, dv_indices: *mut u32, num_devices: *mut u32) -> S {
    // SAFETY: the caller's.
    let Some(n) = (unsafe { num_devices.as_mut() }) else { return RSMI_STATUS_INVALID_ARGS };
    let Some((_, gpus)) = all_processes().into_iter().find(|(q, _)| *q == pid) else {
        return RSMI_STATUS_NOT_FOUND;
    };
    if dv_indices.is_null() {
        *n = gpus.len() as u32;
        return RSMI_STATUS_SUCCESS;
    }
    let count = (*n as usize).min(gpus.len());
    for (i, g) in gpus.iter().take(count).enumerate() {
        // SAFETY: `dv_indices` holds `*n` entries.
        unsafe { *dv_indices.add(i) = g.0 };
    }
    *n = count as u32;
    if count < gpus.len() { RSMI_STATUS_INSUFFICIENT_SIZE } else { RSMI_STATUS_SUCCESS }
}

pub fn rsmi_compute_process_info_by_device_get(pid: u32, dv_ind: u32, proc_: Option<&mut rsmi_process_info_t>) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        let p = proc_.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        let q = processes(&d).into_iter().find(|q| q.pid == pid).ok_or(RSMI_STATUS_NOT_FOUND)?;
        *p = process_info(q.pid, q.vram);
        Ok(())
    })
}

// ---- XGMI and topology ---------------------------------------------------------------------------------------

pub fn rsmi_dev_xgmi_error_status(dv_ind: u32, status_: Option<&mut rsmi_xgmi_status_t::Type>) -> S {
    run(|| {
        chk(dv_ind, status_, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_xgmi_error_reset(dv_ind: u32) -> S {
    run(|| {
        dev(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_xgmi_hive_id_get(dv_ind: u32, hive_id: Option<&mut u64>) -> S {
    run(|| {
        chk(dv_ind, hive_id, |_| false)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

/// The NUMA node of device `i` as ROCm SMI gives it: the GPU's node, 0 for a GPU without one.
pub fn numa_number(d: &Dev) -> u32 {
    d.numa_node().max(0) as u32
}

pub fn rsmi_topo_get_numa_node_number(dv_ind: u32, numa_node: Option<&mut u32>) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        *numa_node.ok_or(RSMI_STATUS_INVALID_ARGS)? = numa_number(&d);
        Ok(())
    })
}

/// The KFD's weights: a GPU's PCIe link to its CPU node, and an XGMI link between GPUs (`kfd_crat.c`).
pub const PCIE_WEIGHT: u64 = 20;
pub const XGMI_WEIGHT: u64 = 15;

/// The NVLink links from `a` to `b`, which are the GPUs' direct links as XGMI's are: (links, NVLink version).
pub fn nvlinks(a: &Dev, b: &Dev) -> (u32, u32) {
    let (mut links, mut version) = (0, 0);
    for l in 0..nvml::NVLINK_MAX_LINKS {
        let mut active = 0;
        if nv!(nvmlDeviceGetNvLinkState(a.handle, l, &mut active)).is_err() || active == 0 {
            continue;
        }
        let mut remote = nvml::PciInfo::default();
        if nv!(nvmlDeviceGetNvLinkRemotePciInfo_v2(a.handle, l, &mut remote)).is_ok()
            && remote.domain == b.pci.domain
            && remote.bus == b.pci.bus
            && remote.device == b.pci.device
        {
            links += 1;
            let _ = nv!(nvmlDeviceGetNvLinkVersion(a.handle, l, &mut version));
        }
    }
    (links, version)
}

/// The link type, hops and weight between two GPUs, as `rsmi_topo_get_link_type` and `rsmi_topo_get_link_weight`
/// derive them from the KFD topology: a direct link (here NVLink) is XGMI, one hop, weight 15; otherwise the path
/// goes through the CPU, PCIe, two hops on one NUMA node (weight 20 + 20), three across nodes (plus the nodes'
/// distance).
pub fn link(a: &Dev, b: &Dev) -> (RSMI_IO_LINK_TYPE, u64, u64) {
    if nvlinks(a, b).0 > 0 {
        return (_RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_XGMI, 1, XGMI_WEIGHT);
    }
    let (na, nb) = (numa_number(a), numa_number(b));
    if na == nb {
        (_RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_PCIEXPRESS, 2, 2 * PCIE_WEIGHT)
    } else {
        match dev::numa_distance(na, nb) {
            Some(w) => (_RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_PCIEXPRESS, 3, 2 * PCIE_WEIGHT + w),
            None => (_RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_PCIEXPRESS, 4, 2 * PCIE_WEIGHT + 10),
        }
    }
}

pub fn rsmi_topo_get_link_weight(dv_ind_src: u32, dv_ind_dst: u32, weight: Option<&mut u64>) -> S {
    run(|| {
        let a = dev(dv_ind_src)?;
        let w = weight.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        let b = dev(dv_ind_dst)?;
        *w = link(&a, &b).2;
        Ok(())
    })
}

/// Bandwidth of an XGMI (NVLink) link pair in MB/s: NVLink moves 25 GB/s a link and direction from version 2 on.
pub fn rsmi_minmax_bandwidth_get(
    dv_ind_src: u32,
    dv_ind_dst: u32,
    min_bandwidth: Option<&mut u64>,
    max_bandwidth: Option<&mut u64>,
) -> S {
    run(|| {
        let a = dev(dv_ind_src)?;
        let (Some(min), Some(max)) = (min_bandwidth, max_bandwidth) else { return Err(RSMI_STATUS_INVALID_ARGS) };
        if dv_ind_src == dv_ind_dst {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        let b = dev(dv_ind_dst)?;
        let (links, _) = nvlinks(&a, &b);
        if links == 0 {
            return Err(RSMI_STATUS_NOT_SUPPORTED);
        }
        *min = 25_000;
        *max = 25_000 * u64::from(links);
        Ok(())
    })
}

/// `CPU_NODE_INDEX` of `rocm_smi.cc`: the destination meaning the GPU's own CPU node.
const CPU_NODE_INDEX: u32 = 0xFFFF_FFFF;

pub fn rsmi_topo_get_link_type(
    dv_ind_src: u32,
    dv_ind_dst: u32,
    hops: Option<&mut u64>,
    type_: Option<&mut RSMI_IO_LINK_TYPE>,
) -> S {
    run(|| {
        let a = dev(dv_ind_src)?;
        let (Some(h), Some(t)) = (hops, type_) else { return Err(RSMI_STATUS_INVALID_ARGS) };
        if dv_ind_dst == CPU_NODE_INDEX {
            *t = _RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_PCIEXPRESS;
            *h = 2;
            return Ok(());
        }
        let b = dev(dv_ind_dst)?;
        let (lt, lh, _) = link(&a, &b);
        *t = lt;
        *h = lh;
        Ok(())
    })
}

#[allow(non_snake_case)]
pub fn rsmi_is_P2P_accessible(dv_ind_src: u32, dv_ind_dst: u32, accessible: Option<&mut bool>) -> S {
    run(|| {
        let a = dev(dv_ind_src)?;
        let acc = accessible.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        let Ok(b) = dev(dv_ind_dst) else {
            *acc = false;
            return Err(RSMI_STATUS_INVALID_ARGS);
        };
        *acc = dv_ind_src == dv_ind_dst || p2p(&a, &b, nvml::P2P_CAPS_INDEX_READ);
        Ok(())
    })
}

/// Whether NVML reports peer capability `index` from `a` to `b`.
pub fn p2p(a: &Dev, b: &Dev, index: c_uint) -> bool {
    let mut s = 1;
    nv!(nvmlDeviceGetP2PStatus(a.handle, b.handle, index, &mut s)).is_ok() && s == nvml::P2P_STATUS_OK
}

// ---- Partitions ----------------------------------------------------------------------------------------------

/// Compute and memory partitions (`current_compute_partition`, `current_memory_partition`): a GPU that cannot be
/// partitioned has neither file.
pub fn rsmi_dev_compute_partition_get(dv_ind: u32, compute_partition: *mut c_char, len: u32) -> S {
    run(|| {
        dev(dv_ind)?;
        if compute_partition.is_null() || len == 0 {
            return Err(RSMI_STATUS_INVALID_ARGS);
        }
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn rsmi_dev_compute_partition_set(dv_ind: u32, _p: rsmi_compute_partition_type_t::Type) -> S {
    run(|| {
        setter(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

/// The partition of an unpartitioned device is 0.
pub fn rsmi_dev_partition_id_get(dv_ind: u32, partition_id: Option<&mut u32>) -> S {
    run(|| {
        let (_, p) = chk(dv_ind, partition_id, |_| true)?;
        *p = 0;
        Ok(())
    })
}

pub fn rsmi_dev_memory_partition_get(dv_ind: u32, memory_partition: *mut c_char, len: u32) -> S {
    rsmi_dev_compute_partition_get(dv_ind, memory_partition, len)
}

pub fn rsmi_dev_memory_partition_capabilities_get(dv_ind: u32, caps: *mut c_char, len: u32) -> S {
    rsmi_dev_compute_partition_get(dv_ind, caps, len)
}

pub fn rsmi_dev_memory_partition_set(dv_ind: u32, _p: rsmi_memory_partition_type_t::Type) -> S {
    run(|| {
        setter(dv_ind)?;
        Err(RSMI_STATUS_NOT_SUPPORTED)
    })
}

// ---- Supported functions -------------------------------------------------------------------------------------

/// A device's supported functions, as `fillSupportedFuncs` maps them: function name, then variants (a sensor or
/// type index) with sub-variants (monitor types), `None` where a level has only the default.
pub struct Funcs(Vec<(CString, Variants)>);

/// A function's variants and their sub-variants (`None`: only the default).
type Variants = Option<Vec<(u64, Option<Vec<u64>>)>>;

fn supported_funcs(d: &Dev) -> Funcs {
    let mut f: BTreeMap<&str, Variants> = BTreeMap::new();
    let plain = [
        "rsmi_dev_id_get",
        "rsmi_dev_vendor_id_get",
        "rsmi_dev_name_get",
        "rsmi_dev_brand_get",
        "rsmi_dev_vendor_name_get",
        "rsmi_dev_subsystem_id_get",
        "rsmi_dev_subsystem_vendor_id_get",
        "rsmi_dev_subsystem_name_get",
        "rsmi_dev_unique_id_get",
        "rsmi_dev_pci_id_get",
        "rsmi_dev_pci_bandwidth_get",
        "rsmi_dev_pci_throughput_get",
        "rsmi_dev_pci_replay_counter_get",
        "rsmi_topo_numa_affinity_get",
        "rsmi_dev_busy_percent_get",
        "rsmi_dev_memory_busy_percent_get",
        "rsmi_dev_current_socket_power_get",
        "rsmi_dev_energy_count_get",
        "rsmi_dev_power_cap_default_get",
        "rsmi_dev_perf_level_get",
        "rsmi_dev_gpu_metrics_info_get",
        "rsmi_dev_vbios_version_get",
        "rsmi_dev_serial_number_get",
        "rsmi_dev_ecc_enabled_get",
    ];
    for p in plain {
        f.insert(p, None);
    }
    if d.render_minor().is_some() {
        f.insert("rsmi_dev_drm_render_minor_get", None);
    }
    f.insert("rsmi_dev_revision_get", None);
    f.insert("rsmi_dev_power_ave_get", Some(vec![(0, None)]));
    f.insert("rsmi_dev_power_cap_get", Some(vec![(0, None)]));
    let mem = vec![
        (u64::from(rsmi_memory_type_t::RSMI_MEM_TYPE_VRAM), None),
        (u64::from(rsmi_memory_type_t::RSMI_MEM_TYPE_VIS_VRAM), None),
    ];
    f.insert("rsmi_dev_memory_total_get", Some(mem.clone()));
    f.insert("rsmi_dev_memory_usage_get", Some(mem));
    f.insert(
        "rsmi_dev_gpu_clk_freq_get",
        Some(vec![
            (u64::from(rsmi_clk_type_t::RSMI_CLK_TYPE_SYS), None),
            (u64::from(rsmi_clk_type_t::RSMI_CLK_TYPE_MEM), None),
        ]),
    );
    let n = fans(d);
    if n > 0 {
        let v: Vec<_> = (0..u64::from(n)).map(|i| (i, None)).collect();
        f.insert("rsmi_dev_fan_speed_get", Some(v.clone()));
        f.insert("rsmi_dev_fan_speed_max_get", Some(v.clone()));
        f.insert("rsmi_dev_fan_rpms_get", Some(v));
    }
    use rsmi_temperature_metric_t::*;
    let mut temps = Vec::new();
    for sensor in [rsmi_temperature_type_t::RSMI_TEMP_TYPE_JUNCTION, rsmi_temperature_type_t::RSMI_TEMP_TYPE_MEMORY] {
        let metrics: Vec<u64> = [RSMI_TEMP_CURRENT, RSMI_TEMP_MAX, RSMI_TEMP_CRITICAL, RSMI_TEMP_EMERGENCY]
            .into_iter()
            .filter(|m| temperature(d, sensor, *m).is_ok())
            .map(u64::from)
            .collect();
        if !metrics.is_empty() {
            temps.push((u64::from(sensor), Some(metrics)));
        }
    }
    if !temps.is_empty() {
        f.insert("rsmi_dev_temp_metric_get", Some(temps));
    }
    if ecc_count(d, rsmi_gpu_block_t::RSMI_GPU_BLOCK_UMC).is_ok() {
        f.insert("rsmi_dev_ecc_count_get", Some(vec![(rsmi_gpu_block_t::RSMI_GPU_BLOCK_UMC, None)]));
        f.insert("rsmi_dev_ecc_status_get", Some(vec![(rsmi_gpu_block_t::RSMI_GPU_BLOCK_UMC, None)]));
    }
    Funcs(f.into_iter().map(|(k, v)| (CString::new(k).unwrap(), v)).collect())
}

/// An iterator handle: over the functions, one function's variants, or one variant's sub-variants.
struct Iter {
    funcs: Arc<Funcs>,
    level: Level,
}

#[derive(Clone, Copy)]
enum Level {
    Func(usize),
    Variant(usize, usize),
    SubVariant(usize, usize, usize),
}

pub fn rsmi_dev_supported_func_iterator_open(dv_ind: u32, handle: Option<&mut rsmi_func_id_iter_handle_t>) -> S {
    run(|| {
        dev(dv_ind)?;
        let h = handle.ok_or(RSMI_STATUS_INVALID_ARGS)?;
        let funcs = state().funcs[dv_ind as usize].clone();
        if funcs.0.is_empty() {
            return Err(RSMI_STATUS_NO_DATA);
        }
        *h = Box::into_raw(Box::new(Iter { funcs, level: Level::Func(0) })).cast();
        Ok(())
    })
}

/// # Safety
/// `h` is null or a handle `rsmi_dev_supported_func_iterator_open` or `rsmi_dev_supported_variant_iterator_open`
/// returned and not closed.
unsafe fn iter<'a>(h: rsmi_func_id_iter_handle_t) -> Option<&'a mut Iter> {
    // SAFETY: the caller's.
    unsafe { h.cast::<Iter>().as_mut() }
}

pub unsafe fn rsmi_dev_supported_variant_iterator_open(
    obj_h: rsmi_func_id_iter_handle_t,
    var_iter: *mut rsmi_func_id_iter_handle_t,
) -> S {
    // SAFETY: the caller's.
    let Some(parent) = (unsafe { iter(obj_h) }) else { return RSMI_STATUS_INVALID_ARGS };
    if var_iter.is_null() || matches!(parent.level, Level::SubVariant(..)) {
        return RSMI_STATUS_INVALID_ARGS;
    }
    let funcs = parent.funcs.clone();
    let level = match parent.level {
        Level::Func(f) => match funcs.0.get(f).and_then(|e| e.1.as_ref()) {
            Some(v) if !v.is_empty() => Level::Variant(f, 0),
            _ => return RSMI_STATUS_NO_DATA,
        },
        Level::Variant(f, v) => match funcs.0.get(f).and_then(|e| e.1.as_ref()).and_then(|vs| vs.get(v)) {
            Some((_, Some(s))) if !s.is_empty() => Level::SubVariant(f, v, 0),
            _ => return RSMI_STATUS_NO_DATA,
        },
        Level::SubVariant(..) => return RSMI_STATUS_INVALID_ARGS,
    };
    // SAFETY: checked non-null; the caller's.
    unsafe { *var_iter = Box::into_raw(Box::new(Iter { funcs, level })).cast() };
    RSMI_STATUS_SUCCESS
}

pub unsafe fn rsmi_func_iter_next(handle: rsmi_func_id_iter_handle_t) -> S {
    // SAFETY: the caller's.
    let Some(it) = (unsafe { iter(handle) }) else { return RSMI_STATUS_INVALID_ARGS };
    let f = &it.funcs.0;
    let (next, len) = match it.level {
        Level::Func(i) => (Level::Func(i + 1), f.len().saturating_sub(i)),
        Level::Variant(fi, i) => (Level::Variant(fi, i + 1), f[fi].1.as_ref().map_or(0, |v| v.len()).saturating_sub(i)),
        Level::SubVariant(fi, vi, i) => (
            Level::SubVariant(fi, vi, i + 1),
            f[fi].1.as_ref().and_then(|v| v[vi].1.as_ref()).map_or(0, |s| s.len()).saturating_sub(i),
        ),
    };
    if len <= 1 {
        return RSMI_STATUS_NO_DATA;
    }
    it.level = next;
    RSMI_STATUS_SUCCESS
}

pub unsafe fn rsmi_dev_supported_func_iterator_close(handle: Option<&mut rsmi_func_id_iter_handle_t>) -> S {
    let Some(h) = handle else { return RSMI_STATUS_INVALID_ARGS };
    if h.is_null() {
        return RSMI_STATUS_INVALID_ARGS;
    }
    // SAFETY: an open handle is a boxed `Iter` (the caller's).
    drop(unsafe { Box::from_raw(h.cast::<Iter>()) });
    *h = std::ptr::null_mut();
    RSMI_STATUS_SUCCESS
}

pub unsafe fn rsmi_func_iter_value_get(
    handle: rsmi_func_id_iter_handle_t,
    value: Option<&mut rsmi_func_id_value_t>,
) -> S {
    let Some(v) = value else { return RSMI_STATUS_INVALID_ARGS };
    // SAFETY: the caller's.
    let Some(it) = (unsafe { iter(handle) }) else { return RSMI_STATUS_INVALID_ARGS };
    let f = &it.funcs.0;
    match it.level {
        Level::Func(i) => match f.get(i) {
            Some(e) => v.name = e.0.as_ptr(),
            None => return RSMI_STATUS_NO_DATA,
        },
        Level::Variant(fi, i) => match f[fi].1.as_ref().and_then(|vs| vs.get(i)) {
            Some(e) => v.id = e.0,
            None => return RSMI_STATUS_NO_DATA,
        },
        Level::SubVariant(fi, vi, i) => {
            match f[fi].1.as_ref().and_then(|vs| vs[vi].1.as_ref()).and_then(|s| s.get(i)) {
                Some(e) => v.id = *e,
                None => return RSMI_STATUS_NO_DATA,
            }
        }
    }
    RSMI_STATUS_SUCCESS
}

// ---- Event notification --------------------------------------------------------------------------------------

/// Starts event notification on a device: an NVML event set, events registered by the mask.
pub fn rsmi_event_notification_init(dv_ind: u32) -> S {
    run(|| {
        dev(dv_ind)?;
        let mut st = state();
        if st.events.contains_key(&dv_ind) {
            return Ok(());
        }
        let mut set = std::ptr::null_mut();
        nv!(nvmlEventSetCreate(&mut set)).map_err(status)?;
        st.events.insert(dv_ind, Events { set, mask: 0 });
        Ok(())
    })
}

/// ROCm SMI's event bit of a type: `RSMI_EVENT_MASK_FROM_INDEX`, bit `type - 1`.
fn event_bit(t: rsmi_evt_notification_type_t::Type) -> u64 {
    1 << (t - 1)
}

/// Enables the events of `mask`: a VM fault is NVML's critical Xid error (an MMU fault is one), a thermal throttle
/// NVML's clock event with a thermal reason. No NVML event corresponds to the others.
pub fn rsmi_event_notification_mask_set(dv_ind: u32, mask: u64) -> S {
    use rsmi_evt_notification_type_t::*;
    run(|| {
        let d = dev(dv_ind)?;
        let mut st = state();
        let ev = st.events.get_mut(&dv_ind).ok_or(RSMI_STATUS_INIT_ERROR)?;
        let mut types = 0;
        if mask & event_bit(RSMI_EVT_NOTIF_VMFAULT) != 0 {
            types |= nvml::EVENT_TYPE_XID_CRITICAL_ERROR;
        }
        if mask & event_bit(RSMI_EVT_NOTIF_THERMAL_THROTTLE) != 0 {
            types |= nvml::EVENT_TYPE_CLOCK;
        }
        if types != 0 {
            nv!(nvmlDeviceRegisterEvents(d.handle, types, ev.set)).map_err(status)?;
        }
        ev.mask = mask;
        Ok(())
    })
}

pub unsafe fn rsmi_event_notification_get(
    timeout_ms: c_int,
    num_elem: *mut u32,
    data: *mut rsmi_evt_notification_data_t,
) -> S {
    use rsmi_evt_notification_type_t::*;
    // SAFETY: the caller's.
    let Some(n) = (unsafe { num_elem.as_mut() }) else { return RSMI_STATUS_INVALID_ARGS };
    if data.is_null() || *n == 0 {
        return RSMI_STATUS_INVALID_ARGS;
    }
    let sets: Vec<(u32, nvml::nvmlEventSet_t, u64)> = state().events.iter().map(|(i, e)| (*i, e.set, e.mask)).collect();
    let mut got = 0usize;
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms.max(0) as u64);
    loop {
        for (dv, set, mask) in &sets {
            while got < *n as usize {
                let mut e = nvml::EventData {
                    device: std::ptr::null_mut(),
                    event_type: 0,
                    event_data: 0,
                    gpu_instance_id: 0,
                    compute_instance_id: 0,
                };
                if nv!(nvmlEventSetWait_v2(*set, &mut e, 0)).is_err() {
                    break;
                }
                let (event, message) = if e.event_type & nvml::EVENT_TYPE_XID_CRITICAL_ERROR != 0 {
                    (RSMI_EVT_NOTIF_VMFAULT, format!("Xid {}", e.event_data))
                } else if e.event_type & nvml::EVENT_TYPE_CLOCK != 0 {
                    let d = state().devs.get(*dv as usize).copied();
                    let mut reasons = 0u64;
                    let thermal = d.is_some_and(|d| {
                        nv!(nvmlDeviceGetCurrentClocksEventReasons(d.handle, &mut reasons)).is_ok()
                            && reasons & nvml::CLOCKS_EVENT_THERMAL != 0
                    });
                    if !thermal {
                        continue;
                    }
                    (RSMI_EVT_NOTIF_THERMAL_THROTTLE, format!("reasons 0x{reasons:x}"))
                } else {
                    continue;
                };
                if mask & event_bit(event) == 0 {
                    continue;
                }
                let mut rec = rsmi_evt_notification_data_t { dv_ind: *dv, event, message: [0; 96] };
                for (dst, src) in rec.message.iter_mut().zip(message.bytes().take(95)) {
                    *dst = src as c_char;
                }
                // SAFETY: `data` holds `*n` records.
                unsafe { *data.add(got) = rec };
                got += 1;
            }
        }
        if got > 0 || std::time::Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    *n = got as u32;
    if got == 0 { RSMI_STATUS_NO_DATA } else { RSMI_STATUS_SUCCESS }
}

pub fn rsmi_event_notification_stop(dv_ind: u32) -> S {
    run(|| {
        dev(dv_ind)?;
        let e = state().events.remove(&dv_ind).ok_or(RSMI_STATUS_INVALID_ARGS)?;
        nv!(nvmlEventSetFree(e.set)).map_err(status)
    })
}

// ---- Metrics header and log ----------------------------------------------------------------------------------

pub fn rsmi_dev_metrics_header_info_get(dv_ind: u32, header_value: Option<&mut metrics_table_header_t>) -> S {
    run(|| {
        let (_, h) = chk(dv_ind, header_value, |_| true)?;
        *h = metrics::header();
        Ok(())
    })
}

/// The XCD count of the device: the profile's XCCs (one where the profile does not know).
pub fn xcds() -> u16 {
    dev::profile().device.xccs.unwrap_or(1) as u16
}

pub fn rsmi_dev_metrics_xcd_counter_get(dv_ind: u32, xcd_counter_value: Option<&mut u16>) -> S {
    run(|| {
        let (_, x) = chk(dv_ind, xcd_counter_value, |_| true)?;
        *x = xcds();
        Ok(())
    })
}

/// Logs the device's metrics, which ROCm SMI writes to its log (nothing without `RSMI_LOGGING`).
pub fn rsmi_dev_metrics_log_get(dv_ind: u32) -> S {
    run(|| {
        let d = dev(dv_ind)?;
        metrics::rsmi(&d)?;
        Ok(())
    })
}
