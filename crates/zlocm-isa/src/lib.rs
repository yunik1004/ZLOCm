//! AMD GPU architectures as data: each source architecture is a [`Profile`] row, with its decoder tables.

pub mod gfx12;
pub mod gfx9;
pub mod hsa_cu_mask;
mod inst;

/// Instruction-encoding family; each has its own decoder namespace in LLVM's AMDGPU TableGen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// GFX9 encodings (gfx950).
    Gfx9,
    /// GFX12 encodings (gfx1250).
    Gfx12,
}

/// Matrix instructions the architecture provides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatrixIsa {
    Mfma,
    Wmma,
}

/// The translated gfx1250 cluster state has a four-bit workgroup count minus one.
pub const GFX1250_MAX_CLUSTER_WORKGROUPS: u32 = 16;

/// What a source architecture is, as the translator and the fake device report need it. Every value was checked
/// against ROCm 7.2.4's compiler: wave size from code object metadata, the LDS limit from
/// the compiler's error, the matrix ISA from which builtins compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// Target name as it appears in code objects, e.g. `gfx950`.
    pub name: &'static str,
    /// `EF_AMDGPU_MACH`: the low byte of a code object's ELF `e_flags`.
    pub elf_mach: u8,
    pub family: Family,
    /// Wavefront size of compiled code.
    pub wave_size: u32,
    /// LDS bytes one workgroup may allocate.
    pub lds_per_workgroup: u32,
    /// VGPRs a lane can address and a SIMD holds per lane (comgr's ISA metadata: `AddressableNumVGPRs`,
    /// `TotalNumVGPRs`).
    pub vgprs: u32,
    pub matrix: MatrixIsa,
    /// The device reported when `ZLOCM_ARCH` names this profile.
    pub device: DeviceInfo,
}

/// Properties the device reports through `hipGetDeviceProperties` when `ZLOCM_ARCH` names the profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub marketing_name: &'static str,
    /// `gcnArchName`, with target features.
    pub gcn_arch_name: &'static str,
    /// `None` where it is not known yet.
    pub compute_units: Option<u32>,
    /// Accelerator complex dies (XCCs); `None` where not known yet.
    pub xccs: Option<u32>,
    /// The PCI device ID of the chip (pci.ids, vendor 1002); `None` where not known yet.
    pub pci_chip_id: Option<u32>,
}

pub const PROFILES: &[Profile] = &[
    Profile {
        name: "gfx950",
        elf_mach: 0x4f,
        family: Family::Gfx9,
        wave_size: 64,
        lds_per_workgroup: 160 * 1024,
        vgprs: 512,
        matrix: MatrixIsa::Mfma,
        device: DeviceInfo {
            marketing_name: "AMD Instinct MI355X",
            gcn_arch_name: "gfx950:sramecc+:xnack-",
            compute_units: Some(256),
            xccs: Some(8),
            pci_chip_id: Some(0x75a3),
        },
    },
    Profile {
        name: "gfx1250",
        elf_mach: 0x49,
        family: Family::Gfx12,
        wave_size: 32,
        lds_per_workgroup: 320 * 1024,
        vgprs: 1024,
        matrix: MatrixIsa::Wmma,
        device: DeviceInfo {
            marketing_name: "AMD Instinct MI455X",
            gcn_arch_name: "gfx1250",
            // AMD's MI455X specifications list 256 WGPs. ROCm/aiter's chip_info.py records 256 as the count
            // gfx1250 reports to the tuner (the count returned by rocminfo).
            compute_units: Some(256),
            xccs: None,
            pci_chip_id: None,
        },
    },
];

/// The profile of `name`; target features after a `:` are ignored (`gfx950:sramecc+` finds `gfx950`).
pub fn profile(name: &str) -> Option<&'static Profile> {
    let base = name.split(':').next().unwrap_or(name);
    PROFILES.iter().find(|p| p.name == base)
}

/// The profile of an `EF_AMDGPU_MACH` value.
pub fn profile_by_mach(mach: u8) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.elf_mach == mach)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-isa/lib.rs"]
mod tests;
