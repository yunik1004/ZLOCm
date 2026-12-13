//! ROCm SMI's C API (librocm_smi64) of zlocm-smi, called as a program calls it, against NVML read directly
//! (common/nvml.rs). Only queries reach the GPU: setters are checked for their argument and permission errors,
//! never called with values that would change the shared GPU. Each test returns early, passing, without NVML or a
//! GPU. ROCm SMI keeps one reference-counted state, so the tests take turns (`lock`).

use std::ffi::{CStr, c_char};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, MutexGuard};
// The C functions are zlocm-smi's exports, linked in, called through their C declarations.
use zlocm_smi as _;
use zlocm_smi_sys::rsmi_status_t::*;
use zlocm_smi_sys::*;

#[path = "common/nvml.rs"]
mod nvml;

/// The tests' turn, with ROCm SMI initialized (and NVML for reference), or `None` without a GPU.
struct Turn {
    nv: nvml::Nvml,
    _g: MutexGuard<'static, ()>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: matches the `rsmi_init` of `turn`.
        assert_eq!(unsafe { rsmi_shut_down() }, RSMI_STATUS_SUCCESS);
    }
}

fn lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn turn() -> Option<Turn> {
    let g = lock();
    let nv = nvml::open()?;
    // SAFETY: ROCm SMI's initialization.
    assert_eq!(unsafe { rsmi_init(0) }, RSMI_STATUS_SUCCESS);
    Some(Turn { nv, _g: g })
}

fn root() -> bool {
    std::fs::metadata("/proc/self").is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == 0)
}

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let s = unsafe { $e };
        assert_eq!(s, RSMI_STATUS_SUCCESS, "{}", stringify!($e))
    }};
}

macro_rules! st {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        unsafe {
            $e
        }
    }};
}

fn cstr(b: &[c_char]) -> String {
    // SAFETY: NUL-terminated by the callee.
    unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned()
}

#[test]
fn init_refcount_and_version() {
    let Some(_t) = turn() else { return };
    // A second reference, released; the turn's stays.
    ok!(rsmi_init(0));
    ok!(rsmi_shut_down());
    let mut v = rsmi_version_t { major: 0, minor: 0, patch: 0, build: null() };
    ok!(rsmi_version_get(&mut v));
    assert_eq!((v.major, v.minor, v.patch), (7, 8, 0));
    // SAFETY: a static string.
    assert_eq!(unsafe { CStr::from_ptr(v.build) }.to_str().unwrap(), "0");
    assert_eq!(st!(rsmi_version_get(null_mut())), RSMI_STATUS_INVALID_ARGS);
}

#[test]
fn shut_down_without_init_is_init_error() {
    let _g = lock();
    if nvml::open().is_none() {
        return;
    }
    // No test holds a reference between turns.
    assert_eq!(st!(rsmi_shut_down()), RSMI_STATUS_INIT_ERROR);
    ok!(rsmi_init(0));
    ok!(rsmi_shut_down());
}

#[test]
fn enumeration_matches_nvml() {
    let Some(t) = turn() else { return };
    let mut n = 0;
    ok!(rsmi_num_monitor_devices(&mut n));
    let devs = t.nv.devices();
    assert_eq!(n as usize, devs.len());
    for (i, d) in devs.iter().enumerate() {
        let i = i as u32;
        let p = t.nv.pci(*d);
        let mut bdf = 0;
        ok!(rsmi_dev_pci_id_get(i, &mut bdf));
        assert_eq!(bdf, u64::from(p.domain) << 32 | u64::from(p.bus) << 8 | u64::from(p.device) << 3);
        let mut name = [0 as c_char; 256];
        ok!(rsmi_dev_name_get(i, name.as_mut_ptr(), 256));
        if std::env::var("ZLOCM_ARCH").is_err() {
            assert_eq!(cstr(&name), t.nv.name(*d));
            let mut id = 1;
            ok!(rsmi_dev_id_get(i, &mut id));
            assert_eq!(id, 0, "device ID as zlocm-hip's hipDeviceAttributePciChipId");
        }
        let mut vendor = 0;
        ok!(rsmi_dev_vendor_id_get(i, &mut vendor));
        assert_eq!(vendor, 0x1002);
        let (mut sub, mut subv) = (0, 0);
        ok!(rsmi_dev_subsystem_id_get(i, &mut sub));
        ok!(rsmi_dev_subsystem_vendor_id_get(i, &mut subv));
        assert_eq!((u32::from(sub) << 16 | u32::from(subv)), p.pci_sub_system_id);
        // The unique ID is the first half of the GPU's UUID.
        let mut uid = 0;
        ok!(rsmi_dev_unique_id_get(i, &mut uid));
        let hex: String = t.nv.uuid(*d).trim_start_matches("GPU-").replace('-', "");
        assert_eq!(format!("{uid:016x}"), hex[..16]);
        let mut vbios = [0 as c_char; 256];
        ok!(rsmi_dev_vbios_version_get(i, vbios.as_mut_ptr(), 256));
        assert_eq!(cstr(&vbios), t.nv.vbios(*d));
        let mut gfx = 0;
        ok!(rsmi_dev_target_graphics_version_get(i, &mut gfx));
        let arch = std::env::var("ZLOCM_ARCH").unwrap_or_else(|_| "gfx950".into());
        assert_eq!(gfx, u64::from_str_radix(arch.trim_start_matches("gfx"), 16).unwrap());
        let mut ids: rsmi_device_identifiers_t = unsafe { std::mem::zeroed() };
        ok!(rsmi_dev_device_identifiers_get(i, &mut ids));
        assert_eq!((ids.bdfid, ids.smi_device_id, ids.partition_id), (bdf, i, 0));
    }
}

#[test]
fn arguments_are_checked() {
    let Some(_t) = turn() else { return };
    let mut n = 0;
    ok!(rsmi_num_monitor_devices(&mut n));
    let mut v = 0u64;
    assert_eq!(st!(rsmi_dev_pci_id_get(n, &mut v)), RSMI_STATUS_INVALID_ARGS);
    assert_eq!(st!(rsmi_dev_pci_id_get(0, null_mut())), RSMI_STATUS_INVALID_ARGS);
    // A query the device does not support: a null result is NOT_SUPPORTED (`CHK_SUPPORT`).
    assert_eq!(st!(rsmi_dev_firmware_version_get(0, 0, null_mut())), RSMI_STATUS_NOT_SUPPORTED);
    let mut name = [0 as c_char; 4];
    assert_eq!(st!(rsmi_dev_name_get(0, name.as_mut_ptr(), 4)), RSMI_STATUS_INSUFFICIENT_SIZE);
    assert_eq!(cstr(&name).len(), 3);
    assert_eq!(st!(rsmi_num_monitor_devices(null_mut())), RSMI_STATUS_INVALID_ARGS);
}

#[test]
fn memory_matches_nvml() {
    let Some(t) = turn() else { return };
    for (i, d) in t.nv.devices().iter().enumerate() {
        let i = i as u32;
        let m = t.nv.memory(*d);
        let (mut total, mut used) = (0, 0);
        ok!(rsmi_dev_memory_total_get(i, rsmi_memory_type_t::RSMI_MEM_TYPE_VRAM, &mut total));
        assert_eq!(total, m.total);
        ok!(rsmi_dev_memory_usage_get(i, rsmi_memory_type_t::RSMI_MEM_TYPE_VRAM, &mut used));
        // Other processes share the GPU: within 1 GiB of NVML's reading a moment before.
        assert!(used.abs_diff(m.used) < 1 << 30, "{used} vs {}", m.used);
        ok!(rsmi_dev_memory_total_get(i, rsmi_memory_type_t::RSMI_MEM_TYPE_VIS_VRAM, &mut total));
        assert_eq!(total, t.nv.bar1_total(*d));
        assert_eq!(
            st!(rsmi_dev_memory_total_get(i, rsmi_memory_type_t::RSMI_MEM_TYPE_GTT, &mut total)),
            RSMI_STATUS_NOT_SUPPORTED
        );
        let mut busy = 101;
        ok!(rsmi_dev_memory_busy_percent_get(i, &mut busy));
        assert!(busy <= 100);
        // Retired pages where NVML keeps them (page retirement; GPUs that remap rows instead have none to list).
        let mut n = 0;
        let r = st!(rsmi_dev_memory_reserved_pages_get(i, &mut n, null_mut()));
        assert!(r == RSMI_STATUS_SUCCESS || r == RSMI_STATUS_NOT_SUPPORTED, "{r}");
    }
}

#[test]
fn sensors_match_nvml() {
    let Some(t) = turn() else { return };
    for (i, d) in t.nv.devices().iter().enumerate() {
        let i = i as u32;
        let mut temp = 0;
        ok!(rsmi_dev_temp_metric_get(
            i,
            rsmi_temperature_type_t::RSMI_TEMP_TYPE_JUNCTION,
            rsmi_temperature_metric_t::RSMI_TEMP_CURRENT,
            &mut temp
        ));
        assert!((temp / 1000).abs_diff(i64::from(t.nv.temperature(*d))) <= 5, "{temp}");
        assert_eq!(
            st!(rsmi_dev_temp_metric_get(
                i,
                rsmi_temperature_type_t::RSMI_TEMP_TYPE_EDGE,
                rsmi_temperature_metric_t::RSMI_TEMP_CURRENT,
                &mut temp
            )),
            RSMI_STATUS_NOT_SUPPORTED
        );
        let mut crit = 0;
        ok!(rsmi_dev_temp_metric_get(
            i,
            rsmi_temperature_type_t::RSMI_TEMP_TYPE_JUNCTION,
            rsmi_temperature_metric_t::RSMI_TEMP_CRITICAL,
            &mut crit
        ));
        assert!(crit > 50_000);
        let mut power = 0;
        ok!(rsmi_dev_current_socket_power_get(i, &mut power));
        let nv = u64::from(t.nv.power(*d)) * 1000;
        assert!(power.abs_diff(nv) < 50_000_000, "{power} vs {nv}");
        let mut cap = 0;
        ok!(rsmi_dev_power_cap_get(i, 0, &mut cap));
        assert_eq!(cap, u64::from(t.nv.power_limit(*d)) * 1000);
        ok!(rsmi_dev_power_cap_default_get(i, &mut cap));
        assert_eq!(cap, u64::from(t.nv.power_limit_default(*d)) * 1000);
        let (mut max, mut min) = (0, 0);
        ok!(rsmi_dev_power_cap_range_get(i, 0, &mut max, &mut min));
        assert!(min <= cap && cap <= max);
        assert_eq!(st!(rsmi_dev_power_cap_get(i, 1, &mut cap)), RSMI_STATUS_NOT_SUPPORTED);
        // Energy in 15.3 uJ units, against NVML's millijoules.
        let (mut e, mut res, mut ts) = (0, 0f32, 0);
        ok!(rsmi_dev_energy_count_get(i, &mut e, &mut res, &mut ts));
        assert_eq!(res, 15.3);
        let uj = e as f64 * f64::from(res);
        let nv_uj = t.nv.energy(*d) as f64 * 1000.0;
        assert!((uj - nv_uj).abs() < 0.01 * nv_uj + 5e6, "{uj} vs {nv_uj}");
        let mut busy = 101;
        ok!(rsmi_dev_busy_percent_get(i, &mut busy));
        assert!(busy <= 100);
        let fans = t.nv.fans(*d);
        let mut speed = 0;
        if fans > 0 {
            ok!(rsmi_dev_fan_speed_get(i, 0, &mut speed));
            assert!((0..=255).contains(&speed));
            let mut max = 0;
            ok!(rsmi_dev_fan_speed_max_get(i, 0, &mut max));
            assert_eq!(max, 255);
        }
        assert_eq!(st!(rsmi_dev_fan_speed_get(i, fans, &mut speed)), RSMI_STATUS_NOT_SUPPORTED);
    }
}

#[test]
fn clocks_and_pcie_match_nvml() {
    let Some(t) = turn() else { return };
    for (i, d) in t.nv.devices().iter().enumerate() {
        let i = i as u32;
        for (clk, nvclk) in [(rsmi_clk_type_t::RSMI_CLK_TYPE_SYS, 0), (rsmi_clk_type_t::RSMI_CLK_TYPE_MEM, 2)] {
            let mut f = rsmi_frequencies_t::default();
            ok!(rsmi_dev_gpu_clk_freq_get(i, clk, &mut f));
            assert!(f.num_supported >= 1 && f.current < f.num_supported);
            let levels = &f.frequency[..f.num_supported as usize];
            assert!(levels.windows(2).all(|w| w[0] < w[1]), "{levels:?}");
            let now = u64::from(t.nv.clock(*d, nvclk)) * 1_000_000;
            assert!(levels[0] <= now + 1_000_000 && now <= levels[levels.len() - 1] + 1_000_000);
        }
        let mut f = rsmi_frequencies_t::default();
        assert_eq!(
            st!(rsmi_dev_gpu_clk_freq_get(i, rsmi_clk_type_t::RSMI_CLK_TYPE_DF, &mut f)),
            RSMI_STATUS_NOT_SUPPORTED
        );
        let mut bw = rsmi_pcie_bandwidth_t::default();
        ok!(rsmi_dev_pci_bandwidth_get(i, &mut bw));
        let (gen_, width) = t.nv.max_link(*d);
        assert_eq!(bw.transfer_rate.num_supported, gen_);
        assert_eq!(bw.lanes[0], width);
        let (mut sent, mut recv, mut mps) = (0, 0, 0);
        ok!(rsmi_dev_pci_throughput_get(i, &mut sent, &mut recv, &mut mps));
        assert_eq!(mps, 256);
        let mut perf = 99;
        ok!(rsmi_dev_perf_level_get(i, &mut perf));
        assert!(perf <= rsmi_dev_perf_level_t::RSMI_DEV_PERF_LEVEL_LAST);
    }
}

#[test]
fn metrics_table() {
    let Some(t) = turn() else { return };
    for (i, d) in t.nv.devices().iter().enumerate() {
        let i = i as u32;
        let mut h = metrics_table_header_t::default();
        ok!(rsmi_dev_metrics_header_info_get(i, &mut h));
        assert_eq!((h.format_revision, h.content_revision), (1, 8));
        let mut m = rsmi_gpu_metrics_t::default();
        ok!(rsmi_dev_gpu_metrics_info_get(i, &mut m));
        assert!(m.average_gfx_activity <= 100);
        assert_eq!(m.temperature_edge, u16::MAX, "no edge sensor");
        assert!(u32::from(m.temperature_hotspot).abs_diff(t.nv.temperature(*d)) <= 5);
        // Watts; the GPU's draw moves between the two readings.
        assert!(u32::from(m.current_socket_power).abs_diff(t.nv.power(*d) / 1000) < 50, "watts");
        assert!(m.current_uclk > 0 && m.current_uclk != u16::MAX);
        let mut x = 0;
        ok!(rsmi_dev_metrics_xcd_counter_get(i, &mut x));
        assert!(x >= 1);
        let mut counters = [rsmi_utilization_counter_t {
            type_: RSMI_UTILIZATION_COUNTER_TYPE::RSMI_COARSE_GRAIN_GFX_ACTIVITY,
            value: 0,
        }];
        let mut ts = 0;
        ok!(rsmi_utilization_count_get(i, counters.as_mut_ptr(), 1, &mut ts));
        assert!(ts > 0);
    }
}

#[test]
fn topology() {
    let Some(t) = turn() else { return };
    let n = t.nv.devices().len() as u32;
    let (mut hops, mut ty, mut w) = (0, 0, 0);
    // A GPU's own CPU node is two PCIe hops away (`CPU_NODE_INDEX`).
    ok!(rsmi_topo_get_link_type(0, u32::MAX, &mut hops, &mut ty));
    assert_eq!((hops, ty), (2, _RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_PCIEXPRESS));
    ok!(rsmi_topo_get_link_type(0, 0, &mut hops, &mut ty));
    ok!(rsmi_topo_get_link_weight(0, 0, &mut w));
    assert_eq!(w, 40);
    let (mut lo, mut hi) = (0, 0);
    assert_eq!(st!(rsmi_minmax_bandwidth_get(0, 0, &mut lo, &mut hi)), RSMI_STATUS_INVALID_ARGS);
    let mut acc = false;
    ok!(rsmi_is_P2P_accessible(0, 0, &mut acc));
    assert!(acc);
    assert_eq!(st!(rsmi_is_P2P_accessible(0, n, &mut acc)), RSMI_STATUS_INVALID_ARGS);
    let mut numa = 0;
    ok!(rsmi_topo_get_numa_node_number(0, &mut numa));
    let mut aff = 0;
    ok!(rsmi_topo_numa_affinity_get(0, &mut aff));
}

#[test]
fn unsupported_features_report_not_supported() {
    let Some(_t) = turn() else { return };
    let mut v = 0u64;
    assert_eq!(st!(rsmi_dev_xgmi_hive_id_get(0, &mut v)), RSMI_STATUS_NOT_SUPPORTED);
    assert_eq!(st!(rsmi_dev_firmware_version_get(0, 0, &mut v)), RSMI_STATUS_NOT_SUPPORTED);
    let mut b = [0 as c_char; 32];
    assert_eq!(st!(rsmi_dev_compute_partition_get(0, b.as_mut_ptr(), 32)), RSMI_STATUS_NOT_SUPPORTED);
    assert_eq!(st!(rsmi_dev_vram_vendor_get(0, b.as_mut_ptr(), 32)), RSMI_STATUS_NOT_SUPPORTED);
    let mut p = 1;
    ok!(rsmi_dev_partition_id_get(0, &mut p));
    assert_eq!(p, 0);
    assert_eq!(
        st!(rsmi_dev_counter_group_supported(0, rsmi_event_group_t::RSMI_EVNT_GRP_XGMI)),
        RSMI_STATUS_NOT_SUPPORTED
    );
    let mut volt = 0;
    assert_eq!(st!(rsmi_dev_volt_metric_get(0, 0, 0, &mut volt)), RSMI_STATUS_NOT_SUPPORTED);
}

#[test]
fn setters_need_root() {
    let Some(_t) = turn() else { return };
    if root() {
        // As root these would change the shared GPU.
        return;
    }
    assert_eq!(st!(rsmi_dev_power_cap_set(0, 0, 1)), RSMI_STATUS_PERMISSION);
    assert_eq!(st!(rsmi_dev_fan_speed_set(0, 0, 0)), RSMI_STATUS_PERMISSION);
    assert_eq!(st!(rsmi_dev_fan_reset(0, 0)), RSMI_STATUS_PERMISSION);
    assert_eq!(
        st!(rsmi_dev_perf_level_set(0, rsmi_dev_perf_level_t::RSMI_DEV_PERF_LEVEL_AUTO)),
        RSMI_STATUS_PERMISSION
    );
    assert_eq!(st!(rsmi_dev_clk_range_set(0, 1, 2, 0)), RSMI_STATUS_PERMISSION);
    assert_eq!(st!(rsmi_dev_gpu_reset(0)), RSMI_STATUS_PERMISSION);
    assert_eq!(st!(rsmi_dev_gpu_clk_freq_set(0, 0, 1)), RSMI_STATUS_PERMISSION);
    // The device is checked first.
    assert_eq!(st!(rsmi_dev_power_cap_set(99, 0, 1)), RSMI_STATUS_INVALID_ARGS);
}

#[test]
fn status_strings() {
    let mut s: *const c_char = null();
    for (code, prefix) in [
        (RSMI_STATUS_SUCCESS, "RSMI_STATUS_SUCCESS: "),
        (RSMI_STATUS_NOT_SUPPORTED, "RSMI_STATUS_NOT_SUPPORTED: "),
        (RSMI_STATUS_UNKNOWN_ERROR, "RSMI_STATUS_UNKNOWN_ERROR: "),
    ] {
        ok!(rsmi_status_string(code, &mut s));
        // SAFETY: a static string.
        assert!(unsafe { CStr::from_ptr(s) }.to_str().unwrap().starts_with(prefix));
    }
    assert_eq!(st!(rsmi_status_string(12345, &mut s)), RSMI_STATUS_UNKNOWN_ERROR);
    assert_eq!(st!(rsmi_status_string(0, null_mut())), RSMI_STATUS_INVALID_ARGS);
}

#[test]
fn supported_function_iterators() {
    let Some(_t) = turn() else { return };
    let mut it: rsmi_func_id_iter_handle_t = null_mut();
    ok!(rsmi_dev_supported_func_iterator_open(0, &mut it));
    let mut names = Vec::new();
    let mut temp_variants = 0;
    loop {
        let mut v = rsmi_func_id_value_t::default();
        ok!(rsmi_func_iter_value_get(it, &mut v));
        // SAFETY: a function iterator's value is a name.
        let name = unsafe { CStr::from_ptr(v.name) }.to_str().unwrap().to_string();
        let mut var: rsmi_func_id_iter_handle_t = null_mut();
        let r = st!(rsmi_dev_supported_variant_iterator_open(it, &mut var));
        if r == RSMI_STATUS_SUCCESS {
            loop {
                if name == "rsmi_dev_temp_metric_get" {
                    temp_variants += 1;
                }
                if st!(rsmi_func_iter_next(var)) == RSMI_STATUS_NO_DATA {
                    break;
                }
            }
            ok!(rsmi_dev_supported_func_iterator_close(&mut var));
            assert!(var.is_null());
        } else {
            assert_eq!(r, RSMI_STATUS_NO_DATA);
        }
        names.push(name);
        if st!(rsmi_func_iter_next(it)) == RSMI_STATUS_NO_DATA {
            break;
        }
    }
    ok!(rsmi_dev_supported_func_iterator_close(&mut it));
    assert!(names.iter().any(|n| n == "rsmi_dev_memory_total_get"));
    assert!(names.iter().any(|n| n == "rsmi_dev_pci_id_get"));
    assert!(temp_variants >= 1);
}

#[test]
fn events_and_processes() {
    let Some(_t) = turn() else { return };
    ok!(rsmi_event_notification_init(0));
    ok!(rsmi_event_notification_mask_set(0, 1 << (rsmi_evt_notification_type_t::RSMI_EVT_NOTIF_THERMAL_THROTTLE - 1)));
    let mut n = 4;
    let mut data = [rsmi_evt_notification_data_t { dv_ind: 0, event: 0, message: [0; 96] }; 4];
    let r = st!(rsmi_event_notification_get(0, &mut n, data.as_mut_ptr()));
    assert!(r == RSMI_STATUS_NO_DATA || r == RSMI_STATUS_SUCCESS);
    ok!(rsmi_event_notification_stop(0));
    let mut count = 0;
    ok!(rsmi_compute_process_info_get(null_mut(), &mut count));
    let mut p = rsmi_process_info_t::default();
    assert_eq!(st!(rsmi_compute_process_info_by_pid_get(u32::MAX, &mut p)), RSMI_STATUS_NOT_FOUND);
    let mut drv = [0 as c_char; 64];
    ok!(rsmi_version_str_get(rsmi_sw_component_t::RSMI_SW_COMP_DRIVER, drv.as_mut_ptr(), 64));
    if let Ok(v) = std::fs::read_to_string("/sys/module/nvidia/version") {
        assert_eq!(cstr(&drv), v.trim());
    }
}
