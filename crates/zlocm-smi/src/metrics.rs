//! The GPU metrics table (`gpu_metrics` of amdgpu, `rsmi_gpu_metrics_t` / `amdsmi_gpu_metrics_t`), filled from
//! NVML: the format MI300-class GPUs give (revision 1.8), every field NVML has no counterpart of left at its
//! all-ones "not supported" value as amdgpu leaves it. The accumulators (activity, energy, partition busy) integrate
//! NVML's samples over the time between reads.

use crate::dev::{self, Dev};
use crate::nvml;
use crate::rsmi::{self, utilization};
use std::collections::BTreeMap;
use std::ffi::c_uint;
use std::sync::Mutex;
use zlocm_smi_sys::*;

type S = rsmi_status_t::Type;

/// The table's header: format 1, content 8 (gfx950's `gpu_metrics_v1_8`).
pub fn header() -> metrics_table_header_t {
    metrics_table_header_t {
        structure_size: size_of::<rsmi_gpu_metrics_t>() as u16,
        format_revision: 1,
        content_revision: 8,
    }
}

/// A device's accumulators.
#[derive(Default)]
struct Acc {
    last_ns: u64,
    gfx: u64,
    mem: u64,
    busy: u64,
    count: u64,
}

/// The accumulators of each device, by BDF.
static ACC: Mutex<BTreeMap<u64, Acc>> = Mutex::new(BTreeMap::new());

fn clock(d: &Dev, c: c_uint) -> u16 {
    let mut v = 0;
    match nv!(nvmlDeviceGetClockInfo(d.handle, c, &mut v)) {
        Ok(()) => v as u16,
        Err(_) => u16::MAX,
    }
}

/// The table of `d`. Fails only when NVML cannot read the GPU's utilization.
pub fn rsmi(d: &Dev) -> Result<rsmi_gpu_metrics_t, S> {
    // SAFETY: the table is plain integers; all ones is amdgpu's "not supported" in every field.
    let mut m: rsmi_gpu_metrics_t = unsafe { std::mem::transmute([0xffu8; size_of::<rsmi_gpu_metrics_t>()]) };
    m.common_header = header();
    let u = utilization(d)?;
    let now = dev::now_ns();
    {
        let mut acc = ACC.lock().unwrap_or_else(|e| e.into_inner());
        let a = acc.entry(d.bdfid()).or_default();
        let ms = if a.last_ns == 0 { 0 } else { now.saturating_sub(a.last_ns) / 1_000_000 };
        a.last_ns = now;
        a.gfx += u64::from(u.gpu) * ms / 100;
        a.mem += u64::from(u.memory) * ms / 100;
        a.busy += u64::from(u.gpu) * ms * 10_000;
        a.count += 1;
        m.gfx_activity_acc = a.gfx as u32;
        m.mem_activity_acc = a.mem as u32;
        // Microseconds, the unit of the residencies below.
        m.accumulation_counter = now / 1000;
        let _ = a.count;
        let xccs = rsmi::xcds().min(8) as usize;
        m.num_partition = 1;
        for x in &mut m.xcp_stats {
            x.gfx_busy_inst = [u32::MAX; 8];
            x.gfx_busy_acc = [u64::MAX; 8];
        }
        for i in 0..xccs {
            m.xcp_stats[0].gfx_busy_inst[i] = u.gpu;
            m.xcp_stats[0].gfx_busy_acc[i] = a.busy;
        }
    }
    m.average_gfx_activity = u.gpu as u16;
    m.average_umc_activity = u.memory as u16;
    let (mut enc, mut dec, mut period) = (0, 0, 0);
    let mm = nv!(nvmlDeviceGetEncoderUtilization(d.handle, &mut enc, &mut period)).is_ok()
        & nv!(nvmlDeviceGetDecoderUtilization(d.handle, &mut dec, &mut period)).is_ok();
    if mm {
        m.average_mm_activity = enc.max(dec) as u16;
        m.vcn_activity[0] = dec as u16;
        m.xcp_stats[0].vcn_busy[0] = dec as u16;
    }
    let mut t = 0;
    if nv!(nvmlDeviceGetTemperature(d.handle, 0, &mut t)).is_ok() {
        m.temperature_hotspot = t as u16;
    }
    if let Ok(t) = rsmi::temperature(d, rsmi_temperature_type_t::RSMI_TEMP_TYPE_MEMORY, 0) {
        m.temperature_mem = (t / 1000) as u16;
    }
    if let Ok(p) = rsmi::power_uw(d) {
        m.current_socket_power = (p / 1_000_000) as u16;
        m.average_socket_power = m.current_socket_power;
    }
    if let Ok(e) = rsmi::energy_count(d) {
        m.energy_accumulator = e;
    }
    m.system_clock_counter = now;
    m.firmware_timestamp = now / 10;
    m.current_gfxclk = clock(d, nvml::CLOCK_GRAPHICS);
    m.average_gfxclk_frequency = m.current_gfxclk;
    m.current_uclk = clock(d, nvml::CLOCK_MEM);
    m.average_uclk_frequency = m.current_uclk;
    m.current_vclk0 = clock(d, nvml::CLOCK_VIDEO);
    m.average_vclk0_frequency = m.current_vclk0;
    for i in 0..rsmi::xcds().min(8) as usize {
        m.current_gfxclks[i] = m.current_gfxclk;
    }
    m.current_vclk0s[0] = m.current_vclk0;
    m.gfxclk_lock_status = 0;
    let mut fan = nvml::FanSpeedInfo { version: (12 | (1 << 24)) as c_uint, fan: 0, speed: 0 };
    if nv!(nvmlDeviceGetFanSpeedRPM(d.handle, &mut fan)).is_ok() {
        m.current_fan_speed = fan.speed as u16;
    }
    if let Ok((cg, cw, _, _)) = rsmi::pcie_link(d) {
        m.pcie_link_width = cw as u16;
        m.pcie_link_speed = (dev::pcie_gen_rate(cg) / 100) as u16;
    }
    let (mut tx, mut rx) = (0, 0);
    if nv!(nvmlDeviceGetPcieThroughput(d.handle, 0, &mut tx)).is_ok()
        && nv!(nvmlDeviceGetPcieThroughput(d.handle, 1, &mut rx)).is_ok()
    {
        // KB/s to GB/s.
        m.pcie_bandwidth_inst = (u64::from(tx) + u64::from(rx)) / 1_000_000;
    }
    let mut replay = 0;
    if nv!(nvmlDeviceGetPcieReplayCounter(d.handle, &mut replay)).is_ok() {
        m.pcie_replay_count_acc = u64::from(replay);
    }
    let mut counters = [
        nvml::FI_DEV_PCIE_REPLAY_ROLLOVER_COUNTER,
        nvml::FI_DEV_PCIE_L0_TO_RECOVERY_COUNTER,
        nvml::FI_DEV_PCIE_COUNT_NAKS_SENT,
        nvml::FI_DEV_PCIE_COUNT_NAKS_RECEIVED,
    ]
    .map(|field_id| nvml::FieldValue { field_id, ..Default::default() });
    if nv!(nvmlDeviceGetFieldValues(d.handle, counters.len() as i32, counters.as_mut_ptr())).is_ok() {
        let [rollover, recovery, sent, received] = counters.map(nvml::FieldValue::unsigned);
        m.pcie_replay_rover_count_acc = rollover.unwrap_or(u64::MAX);
        m.pcie_l0_to_recov_count_acc = recovery.unwrap_or(u64::MAX);
        let nak = |n: Option<u64>| n.and_then(|n| u32::try_from(n).ok()).unwrap_or(u32::MAX);
        m.pcie_nak_sent_count_acc = nak(sent);
        m.pcie_nak_rcvd_count_acc = nak(received);
    }
    m.vram_max_bandwidth = vram_bandwidth(d).unwrap_or(u64::MAX);
    // The time the GPU was held back by its power cap (PPT) or temperature (socket thermal), in microseconds.
    for (policy, field) in [
        (nvml::PERF_POLICY_POWER, &mut m.ppt_residency_acc),
        (nvml::PERF_POLICY_THERMAL, &mut m.socket_thm_residency_acc),
    ] {
        let mut v = nvml::ViolationTime::default();
        if nv!(nvmlDeviceGetViolationStatus(d.handle, policy, &mut v)).is_ok() {
            *field = v.violation_time / 1000;
        }
    }
    Ok(m)
}

/// The VRAM's peak bandwidth in GB/s: two transfers a memory clock (NVML's memory clock is half the data rate) over
/// the bus width.
pub fn vram_bandwidth(d: &Dev) -> Option<u64> {
    let (mut mhz, mut bits) = (0, 0);
    nv!(nvmlDeviceGetMaxClockInfo(d.handle, nvml::CLOCK_MEM, &mut mhz)).ok()?;
    nv!(nvmlDeviceGetMemoryBusWidth(d.handle, &mut bits)).ok()?;
    Some(2 * u64::from(mhz) * u64::from(bits) / 8 / 1000)
}

/// The table in AMD SMI's type, which has ROCm SMI's layout.
pub fn amdsmi(d: &Dev) -> Result<amdsmi_gpu_metrics_t, S> {
    const _: () = assert!(size_of::<amdsmi_gpu_metrics_t>() == size_of::<rsmi_gpu_metrics_t>());
    let m = rsmi(d)?;
    // SAFETY: same size and layout, plain integers.
    Ok(unsafe { std::mem::transmute::<rsmi_gpu_metrics_t, amdsmi_gpu_metrics_t>(m) })
}
