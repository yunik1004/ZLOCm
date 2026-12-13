//! ISAs: ROCr's registry of the ISAs it knows (`core/runtime/isa.cpp`, `IsaRegistry::GetSupportedIsas`), their
//! information, wavefronts and compatibility, and the ISA of an agent and of a code object.

use std::collections::HashMap;
use std::sync::OnceLock;

/// A target feature's setting in an ISA (`IsaFeature`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum F {
    Unsupported,
    Any,
    Disabled,
    Enabled,
}

/// One ISA of the registry.
#[derive(Debug)]
pub struct Isa {
    /// The target id (`gfx950:sramecc+:xnack-`).
    pub target: String,
    pub version: (u32, u32, u32),
    pub sramecc: F,
    pub xnack: F,
    pub wave: u32,
    /// The full name of its generic ISA, if any.
    pub generic: Option<String>,
}

/// The wavefront an ISA has (`hsa_wavefront_t`): one per ISA.
pub struct Wavefront {
    pub size: u32,
}

impl Isa {
    /// `amdgcn-amd-amdhsa--` and the target id.
    pub fn name(&self) -> String {
        format!("amdgcn-amd-amdhsa--{}", self.target)
    }

    /// The processor without features (`gfx950`).
    pub fn processor(&self) -> &str {
        self.target.split(':').next().unwrap_or_default()
    }

    /// The handle of the ISA's wavefront.
    pub fn wavefront(&self) -> &'static Wavefront {
        let w = wavefronts();
        if self.wave == 32 { &w[0] } else { &w[1] }
    }
}

/// The two wavefronts: of 32 and of 64 work-items.
pub fn wavefronts() -> &'static [Wavefront; 2] {
    static WAVES: [Wavefront; 2] = [Wavefront { size: 32 }, Wavefront { size: 64 }];
    &WAVES
}

/// `(target, major, minor, stepping, sramecc, xnack, wavefront size, generic target)`.
type Row = (&'static str, u32, u32, u32, F, F, u32, &'static str);

/// ROCr 7.2.4's table.
#[rustfmt::skip]
const TABLE: &[Row] = &[
    ("gfx700", 7, 0, 0, F::Unsupported, F::Unsupported, 64, ""),
    ("gfx701", 7, 0, 1, F::Unsupported, F::Unsupported, 64, ""),
    ("gfx702", 7, 0, 2, F::Unsupported, F::Unsupported, 64, ""),
    ("gfx801", 8, 0, 1, F::Unsupported, F::Any, 64, ""),
    ("gfx801:xnack-", 8, 0, 1, F::Unsupported, F::Disabled, 64, ""),
    ("gfx801:xnack+", 8, 0, 1, F::Unsupported, F::Enabled, 64, ""),
    ("gfx802", 8, 0, 2, F::Unsupported, F::Unsupported, 64, ""),
    ("gfx803", 8, 0, 3, F::Unsupported, F::Unsupported, 64, ""),
    ("gfx805", 8, 0, 5, F::Unsupported, F::Unsupported, 64, ""),
    ("gfx810", 8, 1, 0, F::Unsupported, F::Any, 64, ""),
    ("gfx810:xnack-", 8, 1, 0, F::Unsupported, F::Disabled, 64, ""),
    ("gfx810:xnack+", 8, 1, 0, F::Unsupported, F::Enabled, 64, ""),
    ("gfx900", 9, 0, 0, F::Unsupported, F::Any, 64, "gfx9-generic"),
    ("gfx900:xnack-", 9, 0, 0, F::Unsupported, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx900:xnack+", 9, 0, 0, F::Unsupported, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx902", 9, 0, 2, F::Unsupported, F::Any, 64, "gfx9-generic"),
    ("gfx902:xnack-", 9, 0, 2, F::Unsupported, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx902:xnack+", 9, 0, 2, F::Unsupported, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx904", 9, 0, 4, F::Unsupported, F::Any, 64, "gfx9-generic"),
    ("gfx904:xnack-", 9, 0, 4, F::Unsupported, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx904:xnack+", 9, 0, 4, F::Unsupported, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx906", 9, 0, 6, F::Any, F::Any, 64, "gfx9-generic"),
    ("gfx906:xnack-", 9, 0, 6, F::Any, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx906:xnack+", 9, 0, 6, F::Any, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx906:sramecc-", 9, 0, 6, F::Disabled, F::Any, 64, "gfx9-generic"),
    ("gfx906:sramecc+", 9, 0, 6, F::Enabled, F::Any, 64, "gfx9-generic"),
    ("gfx906:sramecc-:xnack-", 9, 0, 6, F::Disabled, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx906:sramecc-:xnack+", 9, 0, 6, F::Disabled, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx906:sramecc+:xnack-", 9, 0, 6, F::Enabled, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx906:sramecc+:xnack+", 9, 0, 6, F::Enabled, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx908", 9, 0, 8, F::Any, F::Any, 64, ""),
    ("gfx908:xnack-", 9, 0, 8, F::Any, F::Disabled, 64, ""),
    ("gfx908:xnack+", 9, 0, 8, F::Any, F::Enabled, 64, ""),
    ("gfx908:sramecc-", 9, 0, 8, F::Disabled, F::Any, 64, ""),
    ("gfx908:sramecc+", 9, 0, 8, F::Enabled, F::Any, 64, ""),
    ("gfx908:sramecc-:xnack-", 9, 0, 8, F::Disabled, F::Disabled, 64, ""),
    ("gfx908:sramecc-:xnack+", 9, 0, 8, F::Disabled, F::Enabled, 64, ""),
    ("gfx908:sramecc+:xnack-", 9, 0, 8, F::Enabled, F::Disabled, 64, ""),
    ("gfx908:sramecc+:xnack+", 9, 0, 8, F::Enabled, F::Enabled, 64, ""),
    ("gfx909", 9, 0, 9, F::Unsupported, F::Any, 64, "gfx9-generic"),
    ("gfx909:xnack-", 9, 0, 9, F::Unsupported, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx909:xnack+", 9, 0, 9, F::Unsupported, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx90a", 9, 0, 10, F::Any, F::Any, 64, ""),
    ("gfx90a:xnack-", 9, 0, 10, F::Any, F::Disabled, 64, ""),
    ("gfx90a:xnack+", 9, 0, 10, F::Any, F::Enabled, 64, ""),
    ("gfx90a:sramecc-", 9, 0, 10, F::Disabled, F::Any, 64, ""),
    ("gfx90a:sramecc+", 9, 0, 10, F::Enabled, F::Any, 64, ""),
    ("gfx90a:sramecc-:xnack-", 9, 0, 10, F::Disabled, F::Disabled, 64, ""),
    ("gfx90a:sramecc-:xnack+", 9, 0, 10, F::Disabled, F::Enabled, 64, ""),
    ("gfx90a:sramecc+:xnack-", 9, 0, 10, F::Enabled, F::Disabled, 64, ""),
    ("gfx90a:sramecc+:xnack+", 9, 0, 10, F::Enabled, F::Enabled, 64, ""),
    ("gfx90c", 9, 0, 12, F::Unsupported, F::Any, 64, "gfx9-generic"),
    ("gfx90c:xnack-", 9, 0, 12, F::Unsupported, F::Disabled, 64, "gfx9-generic:xnack-"),
    ("gfx90c:xnack+", 9, 0, 12, F::Unsupported, F::Enabled, 64, "gfx9-generic:xnack+"),
    ("gfx942", 9, 4, 2, F::Any, F::Any, 64, "gfx9-4-generic"),
    ("gfx942:xnack-", 9, 4, 2, F::Any, F::Disabled, 64, "gfx9-4-generic:xnack-"),
    ("gfx942:xnack+", 9, 4, 2, F::Any, F::Enabled, 64, "gfx9-4-generic:xnack+"),
    ("gfx942:sramecc-", 9, 4, 2, F::Disabled, F::Any, 64, "gfx9-4-generic:sramecc-"),
    ("gfx942:sramecc+", 9, 4, 2, F::Enabled, F::Any, 64, "gfx9-4-generic:sramecc+"),
    ("gfx942:sramecc-:xnack-", 9, 4, 2, F::Disabled, F::Disabled, 64, "gfx9-4-generic:sramecc-:xnack-"),
    ("gfx942:sramecc-:xnack+", 9, 4, 2, F::Disabled, F::Enabled, 64, "gfx9-4-generic:sramecc-:xnack+"),
    ("gfx942:sramecc+:xnack-", 9, 4, 2, F::Enabled, F::Disabled, 64, "gfx9-4-generic:sramecc+:xnack-"),
    ("gfx942:sramecc+:xnack+", 9, 4, 2, F::Enabled, F::Enabled, 64, "gfx9-4-generic:sramecc+:xnack+"),
    ("gfx950", 9, 5, 0, F::Any, F::Any, 64, "gfx9-4-generic"),
    ("gfx950:xnack-", 9, 5, 0, F::Any, F::Disabled, 64, "gfx9-4-generic:xnack-"),
    ("gfx950:xnack+", 9, 5, 0, F::Any, F::Enabled, 64, "gfx9-4-generic:xnack+"),
    ("gfx950:sramecc-", 9, 5, 0, F::Disabled, F::Any, 64, "gfx9-4-generic:sramecc-"),
    ("gfx950:sramecc+", 9, 5, 0, F::Enabled, F::Any, 64, "gfx9-4-generic:sramecc+"),
    ("gfx950:sramecc-:xnack-", 9, 5, 0, F::Disabled, F::Disabled, 64, "gfx9-4-generic:sramecc-:xnack-"),
    ("gfx950:sramecc-:xnack+", 9, 5, 0, F::Disabled, F::Enabled, 64, "gfx9-4-generic:sramecc-:xnack+"),
    ("gfx950:sramecc+:xnack-", 9, 5, 0, F::Enabled, F::Disabled, 64, "gfx9-4-generic:sramecc+:xnack-"),
    ("gfx950:sramecc+:xnack+", 9, 5, 0, F::Enabled, F::Enabled, 64, "gfx9-4-generic:sramecc+:xnack+"),
    ("gfx1010", 10, 1, 0, F::Unsupported, F::Any, 32, "gfx10-1-generic"),
    ("gfx1010:xnack-", 10, 1, 0, F::Unsupported, F::Disabled, 32, "gfx10-1-generic:xnack-"),
    ("gfx1010:xnack+", 10, 1, 0, F::Unsupported, F::Enabled, 32, "gfx10-1-generic:xnack+"),
    ("gfx1011", 10, 1, 1, F::Unsupported, F::Any, 32, "gfx10-1-generic"),
    ("gfx1011:xnack-", 10, 1, 1, F::Unsupported, F::Disabled, 32, "gfx10-1-generic:xnack-"),
    ("gfx1011:xnack+", 10, 1, 1, F::Unsupported, F::Enabled, 32, "gfx10-1-generic:xnack+"),
    ("gfx1012", 10, 1, 2, F::Unsupported, F::Any, 32, "gfx10-1-generic"),
    ("gfx1012:xnack-", 10, 1, 2, F::Unsupported, F::Disabled, 32, "gfx10-1-generic:xnack-"),
    ("gfx1012:xnack+", 10, 1, 2, F::Unsupported, F::Enabled, 32, "gfx10-1-generic:xnack+"),
    ("gfx1013", 10, 1, 3, F::Unsupported, F::Any, 32, "gfx10-1-generic"),
    ("gfx1013:xnack-", 10, 1, 3, F::Unsupported, F::Disabled, 32, "gfx10-1-generic:xnack-"),
    ("gfx1013:xnack+", 10, 1, 3, F::Unsupported, F::Enabled, 32, "gfx10-1-generic:xnack+"),
    ("gfx1030", 10, 3, 0, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1031", 10, 3, 1, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1032", 10, 3, 2, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1033", 10, 3, 3, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1034", 10, 3, 4, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1035", 10, 3, 5, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1036", 10, 3, 6, F::Unsupported, F::Unsupported, 32, "gfx10-3-generic"),
    ("gfx1100", 11, 0, 0, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1101", 11, 0, 1, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1102", 11, 0, 2, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1103", 11, 0, 3, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1150", 11, 5, 0, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1151", 11, 5, 1, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1152", 11, 5, 2, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1153", 11, 5, 3, F::Unsupported, F::Unsupported, 32, "gfx11-generic"),
    ("gfx1200", 12, 0, 0, F::Unsupported, F::Unsupported, 32, "gfx12-generic"),
    ("gfx1201", 12, 0, 1, F::Unsupported, F::Unsupported, 32, "gfx12-generic"),
];

/// The minimum generic code object version of each generic ISA (`GetSupportedGenericVersions`).
const GENERIC_VERSIONS: &[&str] = &[
    "gfx9-generic",
    "gfx9-generic:xnack-",
    "gfx9-generic:xnack+",
    "gfx9-4-generic",
    "gfx9-4-generic:xnack-",
    "gfx9-4-generic:xnack+",
    "gfx9-4-generic:sramecc-",
    "gfx9-4-generic:sramecc+",
    "gfx9-4-generic:sramecc-:xnack-",
    "gfx9-4-generic:sramecc-:xnack+",
    "gfx9-4-generic:sramecc+:xnack-",
    "gfx9-4-generic:sramecc+:xnack+",
    "gfx10-1-generic",
    "gfx10-1-generic:xnack-",
    "gfx10-1-generic:xnack+",
    "gfx10-3-generic",
    "gfx11-generic",
    "gfx12-generic",
];

/// The registry by full name.
pub fn registry() -> &'static HashMap<String, &'static Isa> {
    static R: OnceLock<HashMap<String, &'static Isa>> = OnceLock::new();
    R.get_or_init(|| {
        let mut r: HashMap<String, &'static Isa> = HashMap::new();
        for &(target, maj, min, stp, sramecc, xnack, wave, generic) in TABLE {
            let generic_name = (!generic.is_empty()).then(|| format!("amdgcn-amd-amdhsa--{generic}"));
            if let Some(g) = &generic_name {
                // ROCr takes a generic's minor version from after a '.', which no generic name has: 0xFF.
                let minor = 0xFF;
                r.entry(g.clone()).or_insert_with(|| {
                    Box::leak(Box::new(Isa {
                        target: generic.to_string(),
                        version: (maj, minor, 0xFF),
                        sramecc,
                        xnack,
                        wave,
                        generic: None,
                    }))
                });
            }
            let isa = Isa {
                target: target.to_string(),
                version: (maj, min, stp),
                sramecc,
                xnack,
                wave,
                generic: generic_name,
            };
            r.insert(isa.name(), Box::leak(Box::new(isa)));
        }
        r
    })
}

/// The ISA of a full name (`hsa_isa_from_name`), or `None`.
pub fn by_name(name: &str) -> Option<&'static Isa> {
    registry().get(name).copied()
}

/// The ISA of a device whose `gcnArchName` is `arch` (`gfx950:sramecc+:xnack-`): the registry's, or one made from
/// the name for a target ROCr 7.2.4 does not list (gfx1250), with the device's wavefront size.
pub fn for_device(arch: &str, wave: u32) -> &'static Isa {
    if let Some(isa) = by_name(&format!("amdgcn-amd-amdhsa--{arch}")) {
        return isa;
    }
    static MADE: std::sync::Mutex<Vec<&'static Isa>> = std::sync::Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(isa) = made.iter().find(|i| i.target == arch) {
        return isa;
    }
    let processor = arch.split(':').next().unwrap_or_default();
    let feature = |f: &str| {
        if arch.contains(&format!("{f}+")) {
            F::Enabled
        } else if arch.contains(&format!("{f}-")) {
            F::Disabled
        } else {
            F::Unsupported
        }
    };
    // gfxMMmS: the last two hex digits are minor and stepping, the rest the major version.
    let digits = processor.trim_start_matches("gfx");
    let n = digits.len();
    let hex = |s: &str| u32::from_str_radix(s, 16).unwrap_or(0);
    let version = if n >= 3 {
        (digits[..n - 2].parse().unwrap_or(0), hex(&digits[n - 2..n - 1]), hex(&digits[n - 1..]))
    } else {
        (0, 0, 0)
    };
    let isa: &'static Isa = Box::leak(Box::new(Isa {
        target: arch.to_string(),
        version,
        sramecc: feature("sramecc"),
        xnack: feature("xnack"),
        wave,
        generic: None,
    }));
    made.push(isa);
    isa
}

/// `Isa::IsCompatible`: whether code for `code` runs on an agent of `agent` (`generic_version`: the code object's
/// generic version, for a generic ISA).
pub fn compatible(code: &Isa, agent: &Isa, generic_version: u32) -> bool {
    let generic = GENERIC_VERSIONS.iter().any(|g| code.target == *g);
    if matches!(code.sramecc, F::Enabled | F::Disabled) && code.sramecc != agent.sramecc {
        return false;
    }
    if matches!(code.xnack, F::Enabled | F::Disabled) && code.xnack != agent.xnack {
        return false;
    }
    if generic {
        let strip = |s: &str| s.split(':').next().unwrap_or_default().to_string();
        let agent_generic = agent.generic.as_deref().map(|g| strip(g.trim_start_matches("amdgcn-amd-amdhsa--")));
        agent_generic.as_deref() == Some(strip(&code.target).as_str()) && generic_version >= 1
    } else {
        code.version == agent.version
    }
}

/// The ISA of an AMD GPU code object (`e_flags`: `EF_AMDGPU_MACH`, the xnack and sramecc settings and, for a
/// generic one, its version in bits 24 to 31), with its generic version; `None` for an unknown machine.
pub fn of_code_object(elf: &[u8]) -> Option<(&'static Isa, u32)> {
    let mach = zlocm_loader::amdgpu_mach(elf)?;
    let flags = u32::from_le_bytes(elf.get(48..52)?.try_into().ok()?);
    let processor = match zlocm_isa::profile_by_mach(mach) {
        Some(p) => p.name.to_string(),
        None => GENERIC_MACHS.iter().find(|(m, _)| *m == mach)?.1.to_string(),
    };
    let mut target = processor;
    match flags & 0xc00 {
        0x800 => target.push_str(":sramecc-"),
        0xc00 => target.push_str(":sramecc+"),
        _ => {}
    }
    match flags & 0x300 {
        0x200 => target.push_str(":xnack-"),
        0x300 => target.push_str(":xnack+"),
        _ => {}
    }
    let isa = by_name(&format!("amdgcn-amd-amdhsa--{target}"))
        .or_else(|| zlocm_isa::profile_by_mach(mach).map(|p| for_device(&target, p.wave_size)))?;
    Some((isa, flags >> 24))
}

/// `EF_AMDGPU_MACH` of the generic targets (LLVM's `ELF.h`).
const GENERIC_MACHS: &[(u8, &str)] = &[
    (0x51, "gfx9-generic"),
    (0x52, "gfx10-1-generic"),
    (0x53, "gfx10-3-generic"),
    (0x54, "gfx11-generic"),
    (0x59, "gfx12-generic"),
    (0x5f, "gfx9-4-generic"),
];
