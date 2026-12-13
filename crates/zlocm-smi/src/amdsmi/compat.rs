//! AMD SMI 26.5 entry points declared by ROCm 7.14.1 (AMD rocm-systems commit ca887ee8).

#![allow(non_snake_case, non_camel_case_types)]

use super::*;
use std::collections::BTreeMap;

macro_rules! status_entry {
    ($name:ident($($arg:ident: $ty:ty),*) $body:block) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> A {
            call(stringify!($name), || $body)
        }
    };
}

/// E-SMI owns these controls. Use the same failure path as the other CPU queries on a host without E-SMI.
fn cpu_checked(handle: H, valid: bool) -> A {
    if let Err(status) = check_init() {
        return status;
    }
    if !valid {
        return AMDSMI_STATUS_INVAL;
    }
    cpu(handle)
}

macro_rules! cpu_query {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        status_entry!($name(handle: H, $($arg: *mut $ty),*) {
            cpu_checked(handle, true $(&& !$arg.is_null())*)
        });
    )*};
}

cpu_query! {
    amdsmi_get_cpu_cc6_enable(enabled: u8);
    amdsmi_get_cpu_core_ccd_power(power: u32);
    amdsmi_get_cpu_core_eff_floor_freq_limit(freq: u32);
    amdsmi_get_cpu_core_floor_freq_limit(freq: u32);
    amdsmi_get_cpu_dfc_ctrl(enabled: u8);
    amdsmi_get_cpu_eff_floor_freq_limit(freq: u32);
    amdsmi_get_cpu_enabled_commands(read_mask: bool, mask0: u32, mask1: u32, mask2: u32);
    amdsmi_get_cpu_floor_freq_limit(freq: u32);
    amdsmi_get_cpu_pc6_enable(enabled: u8);
    amdsmi_get_cpu_pwr_efficiency_mode(mode: u32, utilization: u32, ppt_limit: u32);
    amdsmi_get_cpu_rail_isofreq_policy(policy: u8);
    amdsmi_get_cpu_sdps_limit(limit: u32);
    amdsmi_get_cpu_svi3_vr_controller_temp(rail: u32, index: u32, temperature: u32);
    amdsmi_get_cpu_tdelta(delta: u8);
    amdsmi_get_cpu_xgmi_pstate_range(min: u8, max: u8);
    amdsmi_set_cpu_rail_isofreq_policy(policy: bool);
}

macro_rules! cpu_setting {
    ($($name:ident($($arg:ident: $ty:ty),*) => $valid:expr;)*) => {$(
        status_entry!($name(handle: H, $($arg: $ty),*) { cpu_checked(handle, $valid) });
    )*};
}

cpu_setting! {
    amdsmi_set_cpu_cc6_enable(enable: u8) => enable <= 1;
    amdsmi_set_cpu_pc6_enable(enable: u8) => enable <= 1;
    amdsmi_set_cpu_core_floor_freq_limit(_freq: u32) => true;
    amdsmi_set_cpu_core_msr_floor_freq_limit(_freq: u32) => true;
    amdsmi_set_cpu_floor_freq_limit(_freq: u32) => true;
    amdsmi_set_cpu_msr_floor_freq_limit(_freq: u32) => true;
    amdsmi_set_cpu_sdps_limit(_limit: u32) => true;
    amdsmi_set_cpu_xgmi_pstate_range(_min: u8, _max: u8) => true;
    amdsmi_get_cpu_dimm_sb_reg(address: u32, lid: u32, offset: u32, space: u32, data: *mut u32)
        => spd_fields_valid(address, lid, offset, space) && !data.is_null();
    amdsmi_set_cpu_dimm_sb_reg(address: u32, lid: u32, offset: u32, space: u32, data: u32)
        => spd_fields_valid(address, lid, offset, space) && data <= 0xff;
}

fn spd_fields_valid(address: u32, lid: u32, offset: u32, space: u32) -> bool {
    address <= 0xff && lid <= 0xf && offset <= 0x7ff && space <= 1
}

status_entry!(amdsmi_set_cpu_dfc_ctrl(handle: H, enabled: *mut u8) {
    if let Err(status) = check_init() {
        return status;
    }
    // SAFETY: the non-null argument points to the requested control value.
    let valid = !handle.is_null() && !enabled.is_null() && unsafe { *enabled } <= 1;
    cpu_checked(handle, valid)
});

status_entry!(amdsmi_get_cpu_freq_range(max: *mut u32, min: *mut u32) {
    run(|| {
        check_init()?;
        if max.is_null() || min.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        Err(esmi_failure())
    })
});

// No AMD NIC or UALoE records are written. These SDK types are only accepted through pointers.
macro_rules! opaque_record {
    ($($name:ident),* $(,)?) => {$(
        #[repr(C)]
        pub struct $name {
            _private: [u8; 0],
        }
    )*};
}

opaque_record! {
    amdsmi_fabric_info_t, amdsmi_fabric_telemetry_t, amdsmi_uma_carveout_info_t,
    amdsmi_nic_asic_info_t, amdsmi_nic_bus_info_t, amdsmi_nic_driver_info_t,
    amdsmi_nic_fw_info_t, amdsmi_nic_numa_info_t, amdsmi_nic_port_info_t,
    amdsmi_nic_rdma_devices_info_t, amdsmi_nic_stat_t,
}

fn gpu_feature(handle: H, valid: bool) -> A {
    run(|| {
        check_init()?;
        if !valid {
            return Err(AMDSMI_STATUS_INVAL);
        }
        gpu(handle)?;
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

fn fabric_feature(handle: H, output: *const c_void) -> A {
    if handle.is_null() || output.is_null() {
        return AMDSMI_STATUS_INVAL;
    }
    gpu_feature(handle, true)
}

status_entry!(amdsmi_alloc_fabric_telemetry(
    handle: H, _mask: u32, telemetry: *mut *mut amdsmi_fabric_telemetry_t
) { fabric_feature(handle, telemetry.cast()) });

status_entry!(amdsmi_get_fabric_telemetry_data(handle: H, telemetry: *mut amdsmi_fabric_telemetry_t) {
    fabric_feature(handle, telemetry.cast())
});

status_entry!(amdsmi_free_fabric_telemetry(handle: H, telemetry: *mut amdsmi_fabric_telemetry_t) {
    fabric_feature(handle, telemetry.cast())
});

status_entry!(amdsmi_get_gpu_fabric_info(handle: H, output: *mut amdsmi_fabric_info_t) {
    fabric_feature(handle, output.cast())
});

status_entry!(amdsmi_get_gpu_uma_carveout_info(handle: H, output: *mut amdsmi_uma_carveout_info_t) {
    gpu_feature(handle, !output.is_null())
});

status_entry!(amdsmi_set_gpu_uma_carveout(handle: H, _index: u32) {
    gpu_feature(handle, true)
});

status_entry!(amdsmi_get_gpu_compute_partition_mem_alloc_mode(handle: H, mode: *mut u32) {
    gpu_feature(handle, !mode.is_null())
});

status_entry!(amdsmi_set_gpu_compute_partition_mem_alloc_mode(handle: H, mode: u32) {
    run(|| {
        check_init()?;
        if !matches!(mode, 1 | 2) {
            return Err(AMDSMI_STATUS_INVAL);
        }
        gpu(handle)?;
        // ROCm SMI's setter checks permissions before it can write the AMD partition attribute.
        Err(if dev::root() { AMDSMI_STATUS_NOT_SUPPORTED } else { AMDSMI_STATUS_NO_PERM })
    })
});

fn nic_feature(handle: H, valid: bool) -> A {
    run(|| {
        check_init()?;
        if !valid {
            return Err(AMDSMI_STATUS_INVAL);
        }
        processor(handle)?;
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

macro_rules! nic_query {
    ($($name:ident($ty:ty);)*) => {$(
        status_entry!($name(handle: H, output: *mut $ty) { nic_feature(handle, !output.is_null()) });
    )*};
}

nic_query! {
    amdsmi_get_nic_asic_info(amdsmi_nic_asic_info_t);
    amdsmi_get_nic_bus_info(amdsmi_nic_bus_info_t);
    amdsmi_get_nic_driver_info(amdsmi_nic_driver_info_t);
    amdsmi_get_nic_numa_info(amdsmi_nic_numa_info_t);
    amdsmi_get_nic_port_info(amdsmi_nic_port_info_t);
    amdsmi_get_nic_rdma_dev_info(amdsmi_nic_rdma_devices_info_t);
}

status_entry!(amdsmi_get_nic_rdma_port_statistics(
    handle: H, _port: u32, _count: *mut u32, _stats: *mut amdsmi_nic_stat_t
) { nic_feature(handle, true) });

// These four entry points return NOT_YET_IMPLEMENTED in the SDK's non-Broadcom build.
status_entry!(amdsmi_get_nic_fw_info(_handle: H, _output: *mut amdsmi_nic_fw_info_t) {
    AMDSMI_STATUS_NOT_YET_IMPLEMENTED
});
status_entry!(amdsmi_get_nic_device_bdf(_handle: H, _output: *mut amdsmi_bdf_t) {
    AMDSMI_STATUS_NOT_YET_IMPLEMENTED
});
status_entry!(amdsmi_get_nic_port_statistics(
    _handle: H, _port: u32, _count: *mut u32, _stats: *mut amdsmi_nic_stat_t
) { AMDSMI_STATUS_NOT_YET_IMPLEMENTED });
status_entry!(amdsmi_get_nic_vendor_statistics(
    _handle: H, _port: u32, _count: *mut u32, _stats: *mut amdsmi_nic_stat_t
) { AMDSMI_STATUS_NOT_YET_IMPLEMENTED });

status_entry!(amdsmi_get_nic_processor_handles(
    socket_handle: amdsmi_socket_handle, count: *mut u32, _handles: *mut H
) {
    run(|| {
        check_init()?;
        // SAFETY: non-null count points at the caller's count.
        let count = unsafe { count.as_mut() }.ok_or(AMDSMI_STATUS_INVAL)?;
        socket(socket_handle)?;
        *count = 0;
        Ok(())
    })
});

#[repr(C)]
pub struct amdsmi_ttm_info_t {
    pub current_pages: u64,
}

status_entry!(amdsmi_get_ttm_info(info: *mut amdsmi_ttm_info_t) {
    run(|| {
        check_init()?;
        // SAFETY: a non-null info points at a caller-provided output record.
        let info = unsafe { info.as_mut() }.ok_or(AMDSMI_STATUS_INVAL)?;
        for module in ["amdttm", "amd_ttm", "ttm"] {
            let path = format!("/sys/module/{module}/parameters/pages_limit");
            let Ok(contents) = std::fs::read_to_string(path) else { continue };
            info.current_pages = contents.trim().parse().map_err(|_| AMDSMI_STATUS_FILE_ERROR)?;
            return Ok(());
        }
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
});

status_entry!(amdsmi_set_ttm_pages_limit(pages: u64) {
    run(|| {
        check_init()?;
        Err(if pages == 0 { AMDSMI_STATUS_INVAL } else { AMDSMI_STATUS_NOT_SUPPORTED })
    })
});

status_entry!(amdsmi_reset_ttm_pages_limit() {
    run(|| {
        check_init()?;
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
});

const MAX_STRING: usize = AMDSMI_MAX_STRING_LENGTH as usize;
const MAX_DEVICES: usize = AMDSMI_MAX_DEVICES as usize;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct amdsmi_proc_gpu_entry_t {
    pub gpu_index: u32,
    pub mem: u64,
    pub engine_usage: amdsmi_proc_info_t_engine_usage_,
    pub memory_usage: amdsmi_proc_info_t_memory_usage_,
    pub cu_occupancy: u32,
    pub evicted_time: u32,
    pub sdma_usage: u64,
    pub reserved: [u32; 8],
}

#[repr(C)]
pub struct amdsmi_proc_info_by_pid_t {
    pub pid: amdsmi_process_handle_t,
    pub name: [c_char; MAX_STRING],
    pub container_name: [c_char; MAX_STRING],
    pub num_gpus: u32,
    pub gpus: [amdsmi_proc_gpu_entry_t; MAX_DEVICES],
}

impl amdsmi_proc_info_by_pid_t {
    fn new(pid: u32) -> Self {
        let mut name = [0; MAX_STRING];
        put(&mut name, &comm(pid));
        Self { pid, name, container_name: [0; MAX_STRING], num_gpus: 0, gpus: Default::default() }
    }
}

status_entry!(amdsmi_get_gpu_process_list_by_pid(
    handles: *mut H, num_processors: u32, output: *mut amdsmi_proc_info_by_pid_t, count: *mut u32
) {
    run(|| {
        check_init()?;
        // SAFETY: a non-null count points at the caller's capacity.
        let count = unsafe { count.as_mut() }.ok_or(AMDSMI_STATUS_INVAL)?;
        if handles.is_null() || num_processors == 0 {
            return Err(AMDSMI_STATUS_INVAL);
        }
        // SAFETY: the caller supplies num_processors handles.
        let handles = unsafe { std::slice::from_raw_parts(handles, num_processors as usize) };
        let mut by_pid = BTreeMap::new();
        for &handle in handles {
            let Ok(index) = gpu(handle) else { continue };
            let Ok(device) = rsmi::dev(index) else { continue };
            for p in rsmi::processes_checked(&device).map_err(map)? {
                let entry = by_pid.entry(p.pid).or_insert_with(|| amdsmi_proc_info_by_pid_t::new(p.pid));
                let Some(gpu) = entry.gpus.get_mut(entry.num_gpus as usize) else { continue };
                gpu.gpu_index = index;
                gpu.mem = p.vram;
                gpu.memory_usage.vram_mem = p.vram;
                entry.num_gpus += 1;
            }
        }
        let capacity = *count;
        *count = by_pid.len() as u32;
        if output.is_null() || capacity == 0 {
            return Ok(());
        }
        for (i, entry) in by_pid.into_values().take(capacity as usize).enumerate() {
            // SAFETY: the caller allocated capacity records.
            unsafe { output.add(i).write(entry) };
        }
        if capacity < *count { Err(AMDSMI_STATUS_OUT_OF_RESOURCES) } else { Ok(()) }
    })
});

#[path = "fabric_telemetry.rs"]
mod fabric_telemetry;

#[unsafe(no_mangle)]
pub extern "C" fn amdsmi_fabric_telem_id_to_string(id: u64) -> *const c_char {
    call("amdsmi_fabric_telem_id_to_string", || fabric_telemetry::name(id).as_ptr())
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-smi/amdsmi_compat.rs"]
mod tests;
