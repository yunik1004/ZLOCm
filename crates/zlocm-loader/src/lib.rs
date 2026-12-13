//! AMD GPU code objects: finding them in host binaries, offload bundles and standalone files, and
//! identifying their architecture; their kernels' descriptors, code and kernarg layout.

pub mod bundle;
pub mod kernel;
pub mod msgpack;
mod offload;

use object::{Object, ObjectSection};
pub use offload::{MAGIC as OFFLOAD_MAGIC, offload_record_size};
use zlocm_isa::Profile;

#[derive(Debug)]
pub enum Error {
    Format(String),
    Unsupported(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Format(s) => write!(f, "malformed: {s}"),
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

const EM_AMDGPU: u16 = 224;

/// One AMD GPU code object (an amdhsa ELF).
#[derive(Clone, Debug)]
pub struct CodeObject {
    /// `EF_AMDGPU_MACH`.
    pub mach: u8,
    pub data: Vec<u8>,
}

impl CodeObject {
    /// The architecture profile, if zlocm knows the architecture.
    pub fn profile(&self) -> Option<&'static Profile> {
        zlocm_isa::profile_by_mach(self.mach)
    }
}

/// `EF_AMDGPU_MACH` of an AMD GPU ELF, or `None` for anything else.
pub fn amdgpu_mach(b: &[u8]) -> Option<u8> {
    let is_elf64_le = b.len() >= 52 && b.starts_with(b"\x7fELF") && b[4] == 2 && b[5] == 1;
    (is_elf64_le && u16::from_le_bytes([b[18], b[19]]) == EM_AMDGPU).then(|| b[48])
}

/// Every AMD GPU code object in `b`, which can be a standalone ELF, a Clang bundle or offload package, or a host
/// ELF with a `.hip_fatbin` or `.llvm.offloading` section.
pub fn extract(b: &[u8]) -> Result<Vec<CodeObject>> {
    extract_where(b, &|mach| mach.is_some())
}

/// The code objects in `b` (as `extract` finds them) for the architecture `EF_AMDGPU_MACH` `mach`.
/// Copies only matching objects. Streams compressed bundles and inflates one compressed offload record at a time.
pub fn extract_for(b: &[u8], mach: u8) -> Result<Vec<CodeObject>> {
    extract_where(b, &|m| m == Some(mach))
}

fn extract_where(b: &[u8], keep: &dyn Fn(Option<u8>) -> bool) -> Result<Vec<CodeObject>> {
    if let Some(mach) = amdgpu_mach(b) {
        return Ok(if keep(Some(mach)) { vec![CodeObject { mach, data: b.to_vec() }] } else { Vec::new() });
    }
    if b.starts_with(offload::MAGIC) {
        return extract_packed(b, keep);
    }
    let keep_entry = |head: &[u8]| keep(amdgpu_mach(head));
    let entries = if b.starts_with(bundle::MAGIC) || b.starts_with(bundle::CCOB_MAGIC) {
        bundle::parse(b, &keep_entry)?.0
    } else if b.starts_with(b"\x7fELF") {
        let file = object::File::parse(b).map_err(|e| Error::Format(format!("host ELF: {e}")))?;
        if let Some(s) = file.section_by_name(".hip_fatbin") {
            bundle::parse_fatbin(s.data().map_err(|e| Error::Format(e.to_string()))?, &keep_entry)?
        } else if let Some(s) = file.section_by_name(".llvm.offloading") {
            return extract_packed(s.data().map_err(|e| Error::Format(e.to_string()))?, keep);
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    Ok(entries.into_iter().filter_map(|e| amdgpu_mach(&e.data).map(|mach| CodeObject { mach, data: e.data })).collect())
}

fn extract_packed(b: &[u8], keep: &dyn Fn(Option<u8>) -> bool) -> Result<Vec<CodeObject>> {
    let mut objects = Vec::new();
    offload::visit_images(b, |data| {
        if let Some(mach) = amdgpu_mach(data)
            && data[16..18] == object::elf::ET_DYN.to_le_bytes()
            && keep(Some(mach))
        {
            objects.push(CodeObject { mach, data: data.to_vec() });
        }
    })?;
    Ok(objects)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-loader/lib.rs"]
mod tests;
