//! zlocm's rocminfo: the GPU agents a ROCm program sees under zlocm, printed as ROCm's rocminfo prints them (which
//! needs the HSA runtime and /dev/kfd, neither of which zlocm has). zlocm-run mounts it over the image's. Each NVIDIA
//! GPU is one agent of the kernel architecture (ZLOCM_ARCH, gfx950 when unset: its name, ISA and wave size), with the
//! GPU's memory (nvidia-smi's) as its global memory pool. As zlocm's HIP device properties: with ZLOCM_ARCH unset,
//! the marketing name and compute units are the real GPU's (the CUDA driver's name and multiprocessor count, through
//! python3; nvidia-smi's name and 0 compute units without it); with ZLOCM_ARCH set, the architecture's profile's
//! (crates/zlocm-isa). Built for x86_64-unknown-linux-musl, statically, so that it runs whatever the image's C library.

use std::process::Command;

/// nvidia-smi's answer to `--query-gpu=FIELD`, a line per GPU; nothing when it fails.
fn smi(field: &str) -> Vec<String> {
    Command::new("nvidia-smi")
        .args([&format!("--query-gpu={field}"), "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// The real GPUs, (multiprocessors, name), in CUDA's device order, from the CUDA driver through python3's ctypes:
/// this program is linked statically (musl), so that it runs in any image, and cannot load libcuda itself.
fn cuda_gpus() -> Option<Vec<(u32, String)>> {
    let script = r#"
import ctypes
cu = ctypes.CDLL("libcuda.so.1")
n = ctypes.c_int()
assert cu.cuInit(0) == 0 and cu.cuDeviceGetCount(ctypes.byref(n)) == 0
for d in range(n.value):
    buf, sms = ctypes.create_string_buffer(256), ctypes.c_int()
    cu.cuDeviceGetName(buf, 256, d)
    cu.cuDeviceGetAttribute(ctypes.byref(sms), 16, d)
    print(sms.value, buf.value.decode())
"#;
    let out = Command::new("python3").args(["-I", "-c", script]).output().ok().filter(|o| o.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    Some(
        text.lines()
            .filter_map(|l| l.split_once(' '))
            .map(|(sms, name)| (sms.parse().unwrap_or(0), name.to_string()))
            .collect(),
    )
}

fn main() {
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty());
    let native = arch.is_none();
    let (arch, mut name, isa, wave, mut cus) = match arch.as_deref() {
        Some("gfx1250") => ("gfx1250", "AMD Instinct MI455X".to_string(), "amdgcn-amd-amdhsa--gfx1250", 32, 256),
        _ => ("gfx950", "AMD Instinct MI355X".to_string(), "amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-", 64, 256),
    };
    // Memory of each GPU in MiB.
    let mem = smi("memory.total");
    let real: Vec<(u32, String)> = if native {
        cuda_gpus().unwrap_or_else(|| smi("name").into_iter().map(|n| (0, n)).collect())
    } else {
        Vec::new()
    };
    let nproc = std::thread::available_parallelism().map_or(1, |n| n.get());
    print!(
        "ROCk module is loaded
=====================
HSA System Attributes
=====================
Runtime Version:         1.18
Runtime Ext Version:     1.15
System Timestamp Freq.:  1000.000000MHz
Machine Model:           LARGE
System Endianness:       LITTLE

==========
HSA Agents
==========
*******
Agent 1
*******
  Name:                    CPU
  Marketing Name:          CPU
  Vendor Name:             CPU
  Device Type:             CPU
  Compute Unit:            {nproc}
"
    );
    for (g, m) in mem.iter().enumerate() {
        let kb = m.trim().parse::<u64>().unwrap_or(0) * 1024;
        if let Some((sms, n)) = real.get(g) {
            (cus, name) = (*sms, n.clone());
        }
        print!(
            "*******
Agent {agent}
*******
  Name:                    {arch}
  Uuid:                    GPU-{g:016x}
  Marketing Name:          {name}
  Vendor Name:             AMD
  Feature:                 KERNEL_DISPATCH
  Profile:                 BASE_PROFILE
  Float Round Mode:        NEAR
  Max Queue Number:        128(0x80)
  Queue Min Size:          64(0x40)
  Queue Max Size:          131072(0x20000)
  Queue Type:              MULTI
  Node:                    {node}
  Device Type:             GPU
  Compute Unit:            {cus}
  SIMDs per CU:            4
  Wavefront Size:          {wave}(0x{wave:x})
  Workgroup Max Size:      1024(0x400)
  Pool Info:
    Pool 1
      Segment:                 GLOBAL; FLAGS: COARSE GRAINED
      Size:                    {kb}(0x{kb:x}) KB
      Allocatable:             TRUE
  ISA Info:
    ISA 1
      Name:                    {isa}
      Machine Models:          HSA_MACHINE_MODEL_LARGE
      Profiles:                HSA_PROFILE_BASE
      Workgroup Max Size:      1024(0x400)
",
            agent = g + 2,
            node = g + 1,
        );
    }
    println!("*** Done ***");
}
