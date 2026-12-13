//! AMD SMI's C API (libamd_smi) of zlocm-smi, called as a program calls it, against NVML read directly
//! (common/nvml.rs) and against AMD SMI's own semantics: initialization and handles, the composite queries torch and
//! the amd-smi CLI use, and the statuses of what the GPU lacks. Setters are checked only for their argument and
//! permission errors. Each test returns early, passing, without NVML or a GPU; they take turns (`lock`), as AMD SMI
//! keeps one reference-counted state.

use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, MutexGuard};
use zlocm_smi_sys::amdsmi_status_t::*;
use zlocm_smi_sys::*;
// The C functions are zlocm-smi's exports, linked in, called through their C declarations.
use zlocm_smi as _;

#[path = "common/nvml.rs"]
mod nvml;

type H = amdsmi_processor_handle;

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let s = unsafe { $e };
        assert_eq!(s, AMDSMI_STATUS_SUCCESS, "{}", stringify!($e))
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

fn lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A turn with AMD SMI initialized for GPUs: NVML, and the GPUs' handles in socket order.
struct Turn {
    nv: nvml::Nvml,
    gpus: Vec<H>,
    _g: MutexGuard<'static, ()>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        ok!(amdsmi_shut_down());
    }
}

fn turn() -> Option<Turn> {
    let g = lock();
    let nv = nvml::open()?;
    ok!(amdsmi_init(u64::from(amdsmi_init_flags_t::AMDSMI_INIT_AMD_GPUS)));
    let mut n = 0;
    ok!(amdsmi_get_socket_handles(&mut n, null_mut()));
    let mut sockets = vec![null_mut(); n as usize];
    ok!(amdsmi_get_socket_handles(&mut n, sockets.as_mut_ptr()));
    let mut gpus = Vec::new();
    for s in sockets {
        let mut k = 0;
        ok!(amdsmi_get_processor_handles(s, &mut k, null_mut()));
        let mut h = vec![null_mut(); k as usize];
        ok!(amdsmi_get_processor_handles(s, &mut k, h.as_mut_ptr()));
        gpus.extend(h);
    }
    Some(Turn { nv, gpus, _g: g })
}

fn cstr(b: &[c_char]) -> String {
    // SAFETY: NUL-terminated by the callee.
    unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned()
}

fn root() -> bool {
    std::fs::metadata("/proc/self").is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == 0)
}

#[test]
fn not_initialized() {
    let _g = lock();
    let mut n = 0;
    assert_eq!(st!(amdsmi_get_socket_handles(&mut n, null_mut())), AMDSMI_STATUS_NOT_INIT);
    // Shutting down without a reference succeeds.
    ok!(amdsmi_shut_down());
    // The first initialization with CPUs: E-SMI's drivers are absent, so AMD SMI returns E-SMI's ESMI_NO_DRV (5)
    // as is and takes no reference.
    if nvml::open().is_some() {
        let all = u64::from(amdsmi_init_flags_t::AMDSMI_INIT_AMD_GPUS | amdsmi_init_flags_t::AMDSMI_INIT_AMD_CPUS);
        assert_eq!(st!(amdsmi_init(all)), 5);
        assert_eq!(st!(amdsmi_get_socket_handles(&mut n, null_mut())), AMDSMI_STATUS_NOT_INIT);
    }
    let mut v = amdsmi_version_t { major: 0, minor: 0, release: 0, build: null() };
    ok!(amdsmi_get_lib_version(&mut v));
    assert_eq!((v.major, v.minor, v.release), (26, 2, 2));
}

#[test]
fn sockets_and_processors() {
    let Some(t) = turn() else { return };
    let devs = t.nv.devices();
    assert_eq!(t.gpus.len(), devs.len());
    let mut n = 0;
    ok!(amdsmi_get_socket_handles(&mut n, null_mut()));
    let mut sockets = vec![null_mut(); n as usize];
    ok!(amdsmi_get_socket_handles(&mut n, sockets.as_mut_ptr()));
    let mut name = [0 as c_char; 64];
    ok!(amdsmi_get_socket_info(sockets[0], 64, name.as_mut_ptr()));
    let p = t.nv.pci(devs[0]);
    assert_eq!(cstr(&name), format!("{:04X}:{:02X}:{:02X}", p.domain, p.bus, p.device));
    assert_eq!(st!(amdsmi_get_socket_info(0x10 as *mut c_void, 64, name.as_mut_ptr())), AMDSMI_STATUS_INVAL);
    for (i, (h, d)) in t.gpus.iter().zip(&devs).enumerate() {
        let mut ty = 0;
        ok!(amdsmi_get_processor_type(*h, &mut ty));
        assert_eq!(ty, AMDSMI_PROCESSOR_TYPE_AMD_GPU);
        ok!(amdsmi_get_processor_info(*h, 64, name.as_mut_ptr()));
        assert_eq!(cstr(&name), i.to_string());
        let mut bdf = amdsmi_bdf_t { as_uint: 0 };
        ok!(amdsmi_get_gpu_device_bdf(*h, &mut bdf));
        let p = t.nv.pci(*d);
        // SAFETY: plain bits.
        let raw = unsafe { bdf.as_uint };
        assert_eq!(raw, u64::from(p.domain) << 16 | u64::from(p.bus) << 8 | u64::from(p.device) << 3);
        let mut back = null_mut();
        ok!(amdsmi_get_processor_handle_from_bdf(bdf, &mut back));
        assert_eq!(back, *h);
    }
    let mut back = null_mut();
    assert_eq!(
        st!(amdsmi_get_processor_handle_from_bdf(amdsmi_bdf_t { as_uint: 0xffff_0000 }, &mut back)),
        AMDSMI_STATUS_API_FAILED
    );
    // Handles AMD SMI never gave out.
    let mut ty = 0;
    assert_eq!(st!(amdsmi_get_processor_type(0x10 as H, &mut ty)), AMDSMI_STATUS_NOT_FOUND);
    assert_eq!(st!(amdsmi_get_processor_type(null_mut(), &mut ty)), AMDSMI_STATUS_INVAL);
    let mut usage = amdsmi_engine_usage_t::default();
    assert_eq!(st!(amdsmi_get_gpu_activity(0x10 as H, &mut usage)), AMDSMI_STATUS_NOT_FOUND);
    let (mut s, mut c, mut g) = (0, 0, 0);
    let mut k = t.gpus.len() as u32;
    let mut handles = t.gpus.clone();
    ok!(amdsmi_get_processor_count_from_handles(handles.as_mut_ptr(), &mut k, &mut s, &mut c, &mut g));
    assert_eq!((s, c, g), (0, 0, t.gpus.len() as u32));
}

#[test]
fn init_refcount_and_cpus() {
    let Some(t) = turn() else { return };
    // A second reference only counts: CPUs are not set up again.
    let all = u64::from(amdsmi_init_flags_t::AMDSMI_INIT_AMD_GPUS | amdsmi_init_flags_t::AMDSMI_INIT_AMD_CPUS);
    ok!(amdsmi_init(all));
    ok!(amdsmi_shut_down());
    let mut n = 0;
    ok!(amdsmi_get_cpu_handles(&mut n, null_mut()));
    assert_eq!(n, 0);
    // A CPU query of a GPU's handle: E-SMI's I/O error while it was never initialized (it has no state), its
    // not-initialized error once its initialization failed (`not_initialized` tried it).
    let mut power = 0;
    let r = st!(amdsmi_get_cpu_socket_power(t.gpus[0], &mut power));
    assert!(r == AMDSMI_STATUS_IO || r == AMDSMI_STATUS_NOT_INIT, "{r}");
    assert_eq!(st!(amdsmi_get_cpu_socket_power(null_mut(), &mut power)), AMDSMI_STATUS_INVAL);
    ok!(amdsmi_get_cpu_socket_count(&mut n));
    assert!(n >= 1);
    let mut msg: *const c_char = null();
    assert_eq!(st!(amdsmi_get_esmi_err_msg(5, &mut msg)), AMDSMI_STATUS_NO_DRV);
    // SAFETY: a static string.
    assert_eq!(unsafe { CStr::from_ptr(msg) }.to_str().unwrap(), "Both Energy, HSMP drivers not present");
}

#[test]
fn identity_matches_nvml_and_hip() {
    let Some(t) = turn() else { return };
    for (h, d) in t.gpus.iter().zip(t.nv.devices()) {
        // SAFETY: plain C arrays and integers.
        let mut a: amdsmi_asic_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_asic_info(*h, &mut a));
        assert_eq!(a.vendor_id, 0x1002);
        let uuid = t.nv.uuid(d).trim_start_matches("GPU-").replace('-', "");
        // torch takes the GPU's UUID from the ASIC serial: the first half of NVIDIA's UUID, as zlocm-hip's.
        assert_eq!(cstr(&a.asic_serial), uuid[..16]);
        let arch = std::env::var("ZLOCM_ARCH").unwrap_or_else(|_| "gfx950".into());
        assert_eq!(a.target_graphics_version, u64::from_str_radix(arch.trim_start_matches("gfx"), 16).unwrap());
        assert!(a.num_of_compute_units > 0 && a.num_of_compute_units != u32::MAX);
        let mut len = 38;
        let mut u = [0 as c_char; 38];
        ok!(amdsmi_get_gpu_device_uuid(*h, &mut len, u.as_mut_ptr()));
        let u = cstr(&u);
        assert_eq!(u.len(), 36);
        assert!(u.ends_with(&uuid[4..16]), "{u}");
        let mut len = 10;
        let mut short = [0 as c_char; 10];
        assert_eq!(st!(amdsmi_get_gpu_device_uuid(*h, &mut len, short.as_mut_ptr())), AMDSMI_STATUS_INVAL);
        // SAFETY: as above.
        let mut e: amdsmi_enumeration_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_enumeration_info(*h, &mut e));
        assert_eq!(cstr(&e.hip_uuid), format!("GPU-{}", &uuid[..16]));
        let mut v: amdsmi_vbios_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_vbios_info(*h, &mut v));
        assert_eq!(cstr(&v.version), t.nv.vbios(d));
        let mut b: amdsmi_board_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_board_info(*h, &mut b));
        let mut drv: amdsmi_driver_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_driver_info(*h, &mut drv));
        assert_eq!(cstr(&drv.driver_name), "nvidia");
        let mut vram: amdsmi_vram_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_vram_info(*h, &mut vram));
        assert_eq!(vram.vram_size, t.nv.memory(d).total / (1 << 20));
        assert_eq!(vram.vram_bit_width, t.nv.bus_width(d));
        let mut mode = 0;
        ok!(amdsmi_get_gpu_virtualization_mode(*h, &mut mode));
        let mut fw: amdsmi_fw_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_fw_info(*h, &mut fw));
        assert_eq!(fw.num_fw_info, 0);
    }
}

#[test]
fn torch_queries_match_nvml() {
    let Some(t) = turn() else { return };
    for (h, d) in t.gpus.iter().zip(t.nv.devices()) {
        let m = t.nv.memory(d);
        let mut v = amdsmi_vram_usage_t::default();
        ok!(amdsmi_get_gpu_vram_usage(*h, &mut v));
        assert_eq!(u64::from(v.vram_total), m.total >> 20);
        assert!(u64::from(v.vram_used).abs_diff(m.used >> 20) < 1024);
        let mut a = amdsmi_engine_usage_t::default();
        ok!(amdsmi_get_gpu_activity(*h, &mut a));
        assert!(a.gfx_activity <= 100 && a.umc_activity <= 100);
        let mut temp = 0;
        ok!(amdsmi_get_temp_metric(
            *h,
            amdsmi_temperature_type_t::AMDSMI_TEMPERATURE_TYPE_HOTSPOT,
            amdsmi_temperature_metric_t::AMDSMI_TEMP_CURRENT,
            &mut temp
        ));
        assert!(temp.abs_diff(i64::from(t.nv.temperature(d))) <= 5);
        assert_eq!(
            st!(amdsmi_get_temp_metric(
                *h,
                amdsmi_temperature_type_t::AMDSMI_TEMPERATURE_TYPE_EDGE,
                amdsmi_temperature_metric_t::AMDSMI_TEMP_CURRENT,
                &mut temp
            )),
            AMDSMI_STATUS_NOT_SUPPORTED
        );
        let mut p = amdsmi_power_info_t::default();
        ok!(amdsmi_get_power_info(*h, &mut p));
        assert!(u64::from(p.current_socket_power).abs_diff(u64::from(t.nv.power(d) / 1000)) < 50);
        assert_eq!(p.socket_power, u64::from(p.current_socket_power));
        assert_eq!(p.power_limit, t.nv.power_limit(d) / 1000);
        let mut c = amdsmi_power_cap_info_t::default();
        ok!(amdsmi_get_power_cap_info(*h, 0, &mut c));
        assert_eq!(c.power_cap, u64::from(t.nv.power_limit(d)) * 1000);
        assert!(c.min_power_cap <= c.power_cap && c.power_cap <= c.max_power_cap);
        let mut on = false;
        ok!(amdsmi_is_gpu_power_management_enabled(*h, &mut on));
        assert!(on);
    }
}

#[test]
fn clocks_pcie_and_metrics() {
    let Some(t) = turn() else { return };
    for (h, d) in t.gpus.iter().zip(t.nv.devices()) {
        let mut c = amdsmi_clk_info_t::default();
        ok!(amdsmi_get_clock_info(*h, amdsmi_clk_type_t::AMDSMI_CLK_TYPE_GFX, &mut c));
        assert!(c.min_clk <= c.clk && c.clk <= c.max_clk + 1, "{c:?}");
        ok!(amdsmi_get_clock_info(*h, amdsmi_clk_type_t::AMDSMI_CLK_TYPE_MEM, &mut c));
        assert!(c.clk.abs_diff(t.nv.clock(d, 2)) <= 1);
        assert_eq!(
            st!(amdsmi_get_clock_info(*h, amdsmi_clk_type_t::AMDSMI_CLK_TYPE_DF, &mut c)),
            AMDSMI_STATUS_NOT_SUPPORTED
        );
        assert_eq!(st!(amdsmi_get_clock_info(*h, 10, &mut c)), AMDSMI_STATUS_INVAL);
        let mut f = amdsmi_frequencies_t::default();
        ok!(amdsmi_get_clk_freq(*h, amdsmi_clk_type_t::AMDSMI_CLK_TYPE_SYS, &mut f));
        assert!(f.num_supported >= 1);
        // SAFETY: plain integers.
        let mut p: amdsmi_pcie_info_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_pcie_info(*h, &mut p));
        let (gen_, width) = t.nv.max_link(d);
        assert_eq!((p.pcie_static.pcie_interface_version, u32::from(p.pcie_static.max_pcie_width)), (gen_, width));
        assert!(p.pcie_metric.pcie_width >= 1 && u32::from(p.pcie_metric.pcie_width) <= width);
        let mut m: amdsmi_gpu_metrics_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_gpu_metrics_info(*h, &mut m));
        assert_eq!(m.common_header.format_revision, 1);
        let mut header = amd_metrics_table_header_t::default();
        ok!(amdsmi_get_gpu_metrics_header_info(*h, &mut header));
        assert_eq!(usize::from(header.structure_size), size_of::<amdsmi_gpu_metrics_t>());
        let (mut e, mut res, mut ts) = (0, 0f32, 0);
        ok!(amdsmi_get_energy_count(*h, &mut e, &mut res, &mut ts));
        assert!(e > 0);
        // The violation status samples twice, 100 ms apart.
        let mut v: amdsmi_violation_status_t = unsafe { std::mem::zeroed() };
        ok!(amdsmi_get_violation_status(*h, &mut v));
        assert!(v.per_ppt_pwr <= 100 && v.per_socket_thrm <= 100, "{} {}", v.per_ppt_pwr, v.per_socket_thrm);
        assert_eq!(v.per_prochot_thrm, u64::MAX);
    }
}

#[test]
fn pcie_error_counters_and_ecc_store_match_the_driver() {
    let Some(t) = turn() else { return };
    for (&h, d) in t.gpus.iter().zip(t.nv.devices()) {
        let expected = match t.nv.ecc_store_validation(d) {
            0 => AMDSMI_STATUS_SUCCESS,
            2 => AMDSMI_STATUS_INVAL,
            4 => AMDSMI_STATUS_NO_PERM,
            6 => AMDSMI_STATUS_NOT_FOUND,
            7 => AMDSMI_STATUS_INSUFFICIENT_SIZE,
            10 => AMDSMI_STATUS_NO_DATA,
            14 => AMDSMI_STATUS_CORRUPTED_EEPROM,
            _ => AMDSMI_STATUS_NOT_SUPPORTED,
        };
        assert_eq!(st!(amdsmi_gpu_validate_ras_eeprom(h)), expected);
        assert_eq!(st!(amdsmi_gpu_validate_ras_eeprom(null_mut())), AMDSMI_STATUS_INVAL);

        let before = t.nv.pcie_error_counters(d);
        let mut pcie = amdsmi_pcie_info_t::default();
        ok!(amdsmi_get_pcie_info(h, &mut pcie));
        let mut metrics = amdsmi_gpu_metrics_t::default();
        ok!(amdsmi_get_gpu_metrics_info(h, &mut metrics));
        let after = t.nv.pcie_error_counters(d);
        let pcie = pcie.pcie_metric;
        let composite = [
            pcie.pcie_replay_roll_over_count,
            pcie.pcie_l0_to_recovery_count,
            pcie.pcie_nak_sent_count,
            pcie.pcie_nak_received_count,
        ];
        let narrow = |value: u32| if value == u32::MAX { u64::MAX } else { u64::from(value) };
        let table = [
            metrics.pcie_replay_rover_count_acc,
            metrics.pcie_l0_to_recov_count_acc,
            narrow(metrics.pcie_nak_sent_count_acc),
            narrow(metrics.pcie_nak_rcvd_count_acc),
        ];
        for (i, (first, last)) in before.into_iter().zip(after).enumerate() {
            match (first, last) {
                (Some(lo), Some(hi)) if lo <= hi && (i < 2 || hi < u64::from(u32::MAX)) => {
                    assert!((lo..=hi).contains(&composite[i]), "PCIe field {i}: {lo}..={hi}, {}", composite[i]);
                    assert!((lo..=hi).contains(&table[i]), "metrics field {i}: {lo}..={hi}, {}", table[i]);
                }
                (None, None) => assert_eq!((composite[i], table[i]), (u64::MAX, u64::MAX)),
                _ => {} // The driver's counter can wrap between reads.
            }
        }
    }
}

#[test]
fn topology_and_processes() {
    let Some(t) = turn() else { return };
    let h = t.gpus[0];
    let (mut hops, mut ty, mut w) = (0, 0, 0);
    ok!(amdsmi_topo_get_link_type(h, h, &mut hops, &mut ty));
    ok!(amdsmi_topo_get_link_weight(h, h, &mut w));
    let mut acc = false;
    ok!(amdsmi_is_P2P_accessible(h, h, &mut acc));
    let mut cap = amdsmi_p2p_capability_t::default();
    assert_eq!(st!(amdsmi_topo_get_p2p_status(h, h, &mut ty, &mut cap)), AMDSMI_STATUS_INVAL);
    // SAFETY: plain integers and pointers.
    let mut near: amdsmi_topology_nearest_t = unsafe { std::mem::zeroed() };
    ok!(amdsmi_get_link_topology_nearest(h, amdsmi_link_type_t::AMDSMI_LINK_TYPE_PCIE, &mut near));
    assert!((near.count as usize) < t.gpus.len());
    let mut n = 0;
    ok!(amdsmi_get_gpu_process_list(h, &mut n, null_mut()));
    let mut cpus = [0u64; 4];
    ok!(amdsmi_get_cpu_affinity_with_scope(
        h,
        4,
        cpus.as_mut_ptr(),
        amdsmi_affinity_scope_t::AMDSMI_AFFINITY_SCOPE_SOCKET
    ));
    assert!(cpus.iter().any(|w| *w != 0));
    assert_eq!(st!(amdsmi_get_cpu_affinity_with_scope(h, 4, cpus.as_mut_ptr(), 7)), AMDSMI_STATUS_INPUT_OUT_OF_BOUNDS);
    let mut k = 0;
    ok!(amdsmi_get_gpu_compute_process_info(null_mut(), &mut k));
}

#[test]
fn absent_features_and_setters() {
    let Some(t) = turn() else { return };
    let h = t.gpus[0];
    // SAFETY: plain integers.
    let mut x: amdsmi_xgmi_info_t = unsafe { std::mem::zeroed() };
    assert_eq!(st!(amdsmi_get_xgmi_info(h, &mut x)), AMDSMI_STATUS_NOT_SUPPORTED);
    let mut pol: amdsmi_dpm_policy_t = unsafe { std::mem::zeroed() };
    assert_eq!(st!(amdsmi_get_soc_pstate(h, &mut pol)), AMDSMI_STATUS_NOT_SUPPORTED);
    let mut b = [0 as c_char; 32];
    assert_eq!(st!(amdsmi_get_gpu_compute_partition(h, b.as_mut_ptr(), 32)), AMDSMI_STATUS_NOT_SUPPORTED);
    let (mut f1, mut f2) = (0, 0);
    assert_eq!(st!(amdsmi_get_gpu_ptl_formats(h, &mut f1, &mut f2)), AMDSMI_STATUS_NOT_SUPPORTED);
    assert_eq!(f1, amdsmi_ptl_data_format_t::AMDSMI_PTL_DATA_FORMAT_INVALID);
    assert_eq!(st!(amdsmi_set_gpu_ptl_formats(h, 1, 1)), AMDSMI_STATUS_UNEXPECTED_DATA);
    assert_eq!(st!(amdsmi_set_gpu_memory_partition(h, 3)), AMDSMI_STATUS_INVAL);
    let mut cper = [0 as c_char; 256];
    let (mut afids, mut na) = ([0u64; 4], 4);
    assert_eq!(
        st!(amdsmi_get_afids_from_cper(cper.as_mut_ptr(), 256, afids.as_mut_ptr(), &mut na)),
        AMDSMI_STATUS_UNEXPECTED_DATA
    );
    cper[..4].copy_from_slice(&[b'C' as c_char, b'P' as c_char, b'E' as c_char, b'R' as c_char]);
    cper[20..24].copy_from_slice(&[0, 4, 0, 0]);
    assert_eq!(
        st!(amdsmi_get_afids_from_cper(cper.as_mut_ptr(), 256, afids.as_mut_ptr(), &mut na)),
        AMDSMI_STATUS_UNEXPECTED_SIZE
    );
    if !root() {
        assert_eq!(st!(amdsmi_set_power_cap(h, 0, 1)), AMDSMI_STATUS_NO_PERM);
        assert_eq!(st!(amdsmi_set_gpu_fan_speed(h, 0, 0)), AMDSMI_STATUS_NO_PERM);
        assert_eq!(st!(amdsmi_reset_gpu(h)), AMDSMI_STATUS_NO_PERM);
        assert_eq!(st!(amdsmi_set_soc_pstate(h, 0)), AMDSMI_STATUS_NO_PERM);
        assert_eq!(st!(amdsmi_gpu_driver_reload()), AMDSMI_STATUS_NO_PERM);
        // SAFETY: plain integers.
        let mut cfg: amdsmi_accelerator_partition_profile_config_t = unsafe { std::mem::zeroed() };
        assert_eq!(st!(amdsmi_get_gpu_accelerator_partition_profile_config(h, &mut cfg)), AMDSMI_STATUS_NO_PERM);
    }
}

#[test]
fn cper_counts_ids_even_when_the_output_array_is_short() {
    let Some(_t) = turn() else { return };
    let registers: [u64; 4] = [0xbaa000000004081b, 0, 0x209600090f00, 0x5d000000];
    let guid = [0x78, 0x0c, 0xac, 0x32, 0x23, 0x26, 0xf6, 0x48, 0xb0, 0xd0, 0x73, 0x65, 0x72, 0x5f, 0xd6, 0xae];
    let mut record = [0u8; 128 + 2 * 72 + 176];
    record[..4].copy_from_slice(b"CPER");
    record[6..10].copy_from_slice(&u32::MAX.to_le_bytes());
    record[10..12].copy_from_slice(&2u16.to_le_bytes());
    let size = record.len() as u32;
    record[20..24].copy_from_slice(&size.to_le_bytes());
    let offset = 128 + 2 * 72;
    // Both descriptors refer to the same AMD crash dump. The API counts IDs per section.
    for descriptor in record[128..offset].as_chunks_mut::<72>().0 {
        descriptor[..4].copy_from_slice(&(offset as u32).to_le_bytes());
        descriptor[4..8].copy_from_slice(&176u32.to_le_bytes());
        descriptor[9] = 1;
        descriptor[16..32].copy_from_slice(&guid);
    }
    let context = &mut record[offset + 128..];
    context[..2].copy_from_slice(&1u16.to_le_bytes());
    context[2..4].copy_from_slice(&32u16.to_le_bytes());
    for (register, bytes) in registers.iter().zip(context[16..].as_chunks_mut::<8>().0) {
        bytes.copy_from_slice(&register.to_le_bytes());
    }
    let mut ids = [u64::MAX; 3];
    let mut count = 1;
    ok!(amdsmi_get_afids_from_cper(record.as_mut_ptr().cast(), size, ids.as_mut_ptr(), &mut count));
    assert_eq!(count, 2);
    assert_eq!(ids, [25, u64::MAX, u64::MAX]);
    ok!(amdsmi_get_afids_from_cper(record.as_mut_ptr().cast(), size, ids.as_mut_ptr(), &mut count));
    assert_eq!(count, 2);
    assert_eq!(ids, [25, 25, u64::MAX]);
}

#[test]
fn status_strings() {
    let mut s: *const c_char = null();
    ok!(amdsmi_status_code_to_string(AMDSMI_STATUS_NOT_SUPPORTED, &mut s));
    // SAFETY: static strings.
    assert_eq!(unsafe { CStr::from_ptr(s) }.to_str().unwrap(), "AMDSMI_STATUS_NOT_SUPPORTED: Command not supported.");
    assert_eq!(st!(amdsmi_status_code_to_string(8, &mut s)), AMDSMI_STATUS_UNKNOWN_ERROR);
    assert_eq!(unsafe { CStr::from_ptr(s) }.to_str().unwrap(), "An unknown error occurred");
}
