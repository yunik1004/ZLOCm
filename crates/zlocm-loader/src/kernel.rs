//! Kernels of an AMDGPU code object: the kernel descriptor (`<name>.kd`), the machine code, and the kernarg
//! layout from the `NT_AMDGPU_METADATA` note.

use crate::msgpack::{self, Value};
use crate::{Error, Result};
use object::{Object, ObjectSection, ObjectSymbol};

/// The 64-byte kernel descriptor (AMDGPUUsage, "Kernel Descriptor").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Descriptor {
    pub group_segment_fixed_size: u32,
    pub private_segment_fixed_size: u32,
    pub kernarg_size: u32,
    pub kernel_code_entry_byte_offset: i64,
    pub compute_pgm_rsrc3: u32,
    pub compute_pgm_rsrc1: u32,
    pub compute_pgm_rsrc2: u32,
    pub kernel_code_properties: u16,
    pub kernarg_preload: u16,
}

impl Descriptor {
    pub fn parse(b: &[u8]) -> Result<Self> {
        if b.len() < 64 {
            return Err(Error::Format("kernel descriptor shorter than 64 bytes".into()));
        }
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let u16_at = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
        Ok(Self {
            group_segment_fixed_size: u32_at(0),
            private_segment_fixed_size: u32_at(4),
            kernarg_size: u32_at(8),
            kernel_code_entry_byte_offset: i64::from_le_bytes(b[16..24].try_into().unwrap()),
            compute_pgm_rsrc3: u32_at(44),
            compute_pgm_rsrc1: u32_at(48),
            compute_pgm_rsrc2: u32_at(52),
            kernel_code_properties: u16_at(56),
            kernarg_preload: u16_at(58),
        })
    }

    /// User SGPRs set up before the kernel starts, in order: (what, count).
    pub fn user_sgprs(&self) -> Vec<(UserSgpr, u32)> {
        let p = self.kernel_code_properties;
        [
            (UserSgpr::PrivateSegmentBuffer, 0, 4),
            (UserSgpr::DispatchPtr, 1, 2),
            (UserSgpr::QueuePtr, 2, 2),
            (UserSgpr::KernargSegmentPtr, 3, 2),
            (UserSgpr::DispatchId, 4, 2),
            (UserSgpr::FlatScratchInit, 5, 2),
            (UserSgpr::PrivateSegmentSize, 6, 1),
        ]
        .into_iter()
        .filter(|&(_, bit, _)| p >> bit & 1 == 1)
        .map(|(u, _, n)| (u, n))
        .collect()
    }

    /// The number of user SGPRs (`USER_SGPR_COUNT`), system SGPRs following them.
    pub fn user_sgpr_count(&self) -> u32 {
        (self.compute_pgm_rsrc2 >> 1) & 0x1f
    }
    /// gfx1250's user SGPR count: six bits, up to 32 (bit 6 is GFX9's trap-handler enable).
    pub fn user_sgpr_count_gfx1250(&self) -> u32 {
        (self.compute_pgm_rsrc2 >> 1) & 0x3f
    }
    /// Scratch wave offset SGPR (`ENABLE_PRIVATE_SEGMENT`).
    pub fn private_segment(&self) -> bool {
        self.compute_pgm_rsrc2 & 1 == 1
    }
    /// Workgroup id SGPRs enabled, x, y, z.
    pub fn workgroup_ids(&self) -> [bool; 3] {
        [7, 8, 9].map(|b| self.compute_pgm_rsrc2 >> b & 1 == 1)
    }
    pub fn workgroup_info(&self) -> bool {
        self.compute_pgm_rsrc2 >> 10 & 1 == 1
    }
    /// Work-item id VGPRs enabled beyond x: 0 x, 1 x y, 2 x y z.
    pub fn workitem_ids(&self) -> u32 {
        (self.compute_pgm_rsrc2 >> 11) & 3
    }
    pub fn wavefront_size32(&self) -> bool {
        self.kernel_code_properties >> 10 & 1 == 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserSgpr {
    PrivateSegmentBuffer,
    DispatchPtr,
    QueuePtr,
    KernargSegmentPtr,
    DispatchId,
    FlatScratchInit,
    PrivateSegmentSize,
}

/// One kernarg segment entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arg {
    pub offset: u32,
    pub size: u32,
    /// `.value_kind`: `by_value`, `global_buffer`, `hidden_block_count_x`, ...
    pub kind: String,
}

impl Arg {
    /// Explicit arguments come from the launch; hidden ones the runtime fills.
    pub fn hidden(&self) -> bool {
        self.kind.starts_with("hidden_")
    }
}

#[derive(Clone, Debug)]
pub struct Kernel {
    pub name: String,
    pub descriptor: Descriptor,
    /// The kernel's machine code, from its entry to the end of its function symbol.
    pub code: Vec<u8>,
    /// Virtual address of the code's first byte in the code object.
    pub entry: u64,
    pub args: Vec<Arg>,
    pub kernarg_size: u32,
    pub wavefront_size: u32,
    pub group_segment_fixed_size: u32,
    pub private_segment_fixed_size: u32,
    pub max_flat_workgroup_size: u32,
    /// Fixed workgroup dimensions of a gfx1250 cluster (`.cluster_dims`).
    pub cluster_dims: Option<[u32; 3]>,
    /// VGPRs a work-item uses (`.vgpr_count`).
    pub vgpr_count: u32,
    /// Whether every workgroup must be whole (`.uniform_work_group_size`): a grid size that is not a multiple
    /// of the workgroup size is then refused.
    pub uniform_work_group_size: bool,
}

/// The kernel named `name` in the code object `elf`.
pub fn kernel(elf: &[u8], name: &str) -> Result<Kernel> {
    kernels(elf)?.into_iter().find(|k| k.name == name).ok_or_else(|| Error::Format(format!("no kernel {name}")))
}

/// `elf`, or a copy of it in `copy` when it is not 8-byte aligned, as the ELF parser wants it.
fn aligned<'a>(elf: &'a [u8], copy: &'a mut Vec<u64>) -> &'a [u8] {
    if elf.as_ptr().align_offset(8) == 0 {
        return elf;
    }
    *copy = elf.chunks(8).map(|c| c.iter().rev().fold(0, |v, &b| v << 8 | b as u64)).collect();
    // SAFETY: `copy` holds `elf`'s bytes in order (little-endian words), and is borrowed as long as the result.
    let bytes = unsafe { std::slice::from_raw_parts(copy.as_ptr() as *const u8, copy.len() * 8) };
    &bytes[..elf.len()]
}

/// Every kernel the metadata of code object `elf` lists.
pub fn kernels(elf: &[u8]) -> Result<Vec<Kernel>> {
    let mut copy = Vec::new();
    let elf = aligned(elf, &mut copy);
    let file = object::File::parse(elf).map_err(|e| Error::Format(format!("code object: {e}")))?;
    let meta = metadata(&file)?;
    let read = |addr: u64, len: u64| -> Result<Vec<u8>> {
        for s in file.sections() {
            if let Some(d) = s.data_range(addr, len).map_err(|e| Error::Format(e.to_string()))? {
                return Ok(d.to_vec());
            }
        }
        Err(Error::Format(format!("no section holds {len} bytes at {addr:#x}")))
    };
    // Symbol addresses by name, the sizes of sized functions by address, and every function's start.
    let mut addresses = std::collections::HashMap::new();
    let mut sizes = std::collections::HashMap::new();
    let mut starts = Vec::new();
    let dynamic_only = file.symbols().next().is_none();
    for y in file.symbols().chain(file.dynamic_symbols().filter(|_| dynamic_only)) {
        if let Ok(name) = y.name() {
            addresses.entry(name).or_insert(y.address());
        }
        if y.kind() == object::SymbolKind::Text {
            starts.push(y.address());
            if y.size() > 0 {
                sizes.entry(y.address()).or_insert(y.size());
            }
        }
    }
    starts.sort_unstable();
    starts.dedup();
    // A function without a size (hand-written assembly, as Tensile's) runs to the next function or the end of its
    // section.
    let extent = |entry: u64| -> Option<u64> {
        if let Some(&size) = sizes.get(&entry) {
            return Some(size);
        }
        starts.binary_search(&entry).ok()?;
        let section_end = file.sections().find_map(|s| {
            let end = s.address().checked_add(s.size())?;
            (s.address()..end).contains(&entry).then_some(end)
        })?;
        let next = starts.iter().copied().find(|&a| a > entry).unwrap_or(u64::MAX);
        Some(next.min(section_end) - entry)
    };
    let mut out = Vec::new();
    for k in meta.get("amdhsa.kernels").map(Value::as_array).unwrap_or_default() {
        let s = |key| k.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let (name, symbol) = (s(".name"), s(".symbol"));
        let kd = *addresses.get(symbol.as_str()).ok_or_else(|| Error::Format(format!("no symbol {symbol}")))?;
        let descriptor = Descriptor::parse(&read(kd, 64)?)?;
        let entry = kd
            .checked_add_signed(descriptor.kernel_code_entry_byte_offset)
            .ok_or_else(|| Error::Format(format!("{name}: invalid kernel entry offset")))?;
        let size = extent(entry)
            .ok_or_else(|| Error::Format(format!("{name}: no function symbol at its entry {entry:#x}")))?;
        let n = |key| metadata_unsigned(k, key, &name);
        let cluster_dims = k
            .get(".cluster_dims")
            .map(|value| {
                let invalid = || Error::Format(format!("{name}: invalid .cluster_dims"));
                let [x, y, z] = value.as_array() else {
                    return Err(invalid());
                };
                let dim = |value: &Value| {
                    value.as_int().and_then(|v| u32::try_from(v).ok()).filter(|&v| v != 0).ok_or_else(invalid)
                };
                Ok([dim(x)?, dim(y)?, dim(z)?])
            })
            .transpose()?;
        let kernarg_size = n(".kernarg_segment_size")?;
        let arg_limit = kernarg_size.max(descriptor.kernarg_size);
        let args = k
            .get(".args")
            .map(Value::as_array)
            .unwrap_or_default()
            .iter()
            .map(|a| {
                let offset = metadata_unsigned(a, ".offset", &name)?;
                let size = metadata_unsigned(a, ".size", &name)?;
                if offset.checked_add(size).is_none_or(|end| end > arg_limit) {
                    return Err(Error::Format(format!("{name}: kernel argument exceeds its segment")));
                }
                let kind = a.get(".value_kind").and_then(Value::as_str).unwrap_or_default().to_string();
                Ok(Arg { offset, size, kind })
            })
            .collect::<Result<_>>()?;
        out.push(Kernel {
            code: read(entry, size)?,
            entry,
            descriptor,
            args,
            kernarg_size,
            wavefront_size: n(".wavefront_size")?,
            group_segment_fixed_size: n(".group_segment_fixed_size")?,
            private_segment_fixed_size: n(".private_segment_fixed_size")?,
            max_flat_workgroup_size: n(".max_flat_workgroup_size")?,
            cluster_dims,
            vgpr_count: n(".vgpr_count")?,
            uniform_work_group_size: n(".uniform_work_group_size")? != 0,
            name,
        });
    }
    Ok(out)
}

/// An unsigned metadata field. Absent fields retain the code object's default of zero.
fn metadata_unsigned(value: &Value, key: &str, name: &str) -> Result<u32> {
    let Some(x) = value.get(key) else { return Ok(0) };
    x.as_int()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| Error::Format(format!("{name}: {key} is not an unsigned 32-bit integer")))
}

/// A code object laid out for loading: its `PT_LOAD` segments at their virtual addresses, and the relocations to
/// apply once its load address is known.
#[derive(Clone, Debug, Default)]
pub struct Image {
    /// Bytes from address 0 to the end of the last segment.
    pub size: u64,
    /// (virtual address, file bytes); the rest of each segment's memory is zero.
    pub segments: Vec<(u64, Vec<u8>)>,
    /// The executable segments' address ranges (start, end): where code is.
    pub executable: Vec<(u64, u64)>,
    /// `R_AMDGPU_RELATIVE64`, and `R_AMDGPU_ABS64` to a symbol of the image (its value folded into the addend): the
    /// 64-bit word at the offset becomes load address + addend.
    pub relative: Vec<(u64, i64)>,
    /// The other relocations to a symbol ROCr's loader applies (`ExecutableImpl::ApplyDynamicRelocation`).
    pub symbolic: Vec<Symbolic>,
    /// Other dynamic relocation types present, which ROCr's loader refuses (`HSA_STATUS_ERROR_INVALID_CODE_OBJECT`),
    /// and relocations to a symbol of a kind it does not take.
    pub unsupported_relocations: Vec<u32>,
    /// Symbols: (name, virtual address, size) of every defined data or function symbol.
    pub symbols: Vec<(String, u64, u64)>,
    /// Virtual addresses of the defined function symbols (kernels among them).
    pub functions: Vec<u64>,
    /// Ranges (start, end) of another code object's image placed in this one for translation, each with the
    /// distance (`delta`) of its code in device memory from where it lies here: code at `a` there runs at the code
    /// base + `a` + `delta` (its own image's copy, wherever that is). Empty for a code object's own image.
    pub displaced: Vec<(u64, u64, i64)>,
}

impl Image {
    /// The distance in device memory of the code at `offset` from its place in the image (`displaced`).
    pub fn delta(&self, offset: u64) -> i64 {
        self.displaced.iter().find(|&&(s, e, _)| s <= offset && offset < e).map_or(0, |&(_, _, d)| d)
    }
}

/// A relocation to a symbol: the word at `offset` gets the symbol's address plus `addend` (its low or high half, or
/// all 64 bits, by `kind`).
#[derive(Clone, Copy, Debug)]
pub struct Symbolic {
    pub offset: u64,
    pub kind: SymbolicKind,
    /// The symbol's virtual address in the image; None for an external symbol (`STT_NOTYPE`), which only HSA's
    /// agent variables define and is undefined for HIP's modules.
    pub target: Option<u64>,
    pub addend: i64,
}

/// What a symbolic relocation writes: `R_AMDGPU_ABS32_LO` (the address's low 32 bits), `R_AMDGPU_ABS32_HI` (its
/// high 32 bits), `R_AMDGPU_ABS64` (all of it), `R_AMDGPU_ABS32` (its low 32 bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolicKind {
    Abs32Lo,
    Abs32Hi,
    Abs64,
    Abs32,
}

/// `elf` laid out for loading.
pub fn image(elf: &[u8]) -> Result<Image> {
    let mut copy = Vec::new();
    let elf = aligned(elf, &mut copy);
    let file = object::read::elf::ElfFile64::<object::LittleEndian>::parse(elf)
        .map_err(|e| Error::Format(format!("code object: {e}")))?;
    use object::ObjectSymbolTable;
    use object::read::elf::ProgramHeader;
    let mut img = Image::default();
    let endian = object::LittleEndian;
    for ph in file.elf_program_headers() {
        if ph.p_type(endian) != object::elf::PT_LOAD {
            continue;
        }
        let data = ph.data(endian, elf).map_err(|_| Error::Format("segment data".into()))?;
        let vaddr = ph.p_vaddr(endian);
        let end = vaddr
            .checked_add(ph.p_memsz(endian))
            .ok_or_else(|| Error::Format("load segment address range overflows".into()))?;
        if data.len() as u64 > ph.p_memsz(endian) {
            return Err(Error::Format("load segment data exceeds its memory size".into()));
        }
        img.size = img.size.max(end);
        if ph.p_flags(endian) & object::elf::PF_X != 0 {
            img.executable.push((vaddr, vaddr + data.len() as u64));
        }
        img.segments.push((vaddr, data.to_vec()));
    }
    for s in file.sections() {
        if s.name() != Ok(".rela.dyn") {
            continue;
        }
        let d = s.data().map_err(|e| Error::Format(e.to_string()))?;
        for r in d.as_chunks::<24>().0 {
            let off = u64::from_le_bytes(r[0..8].try_into().unwrap());
            let ty = u64::from_le_bytes(r[8..16].try_into().unwrap()) as u32;
            let addend = i64::from_le_bytes(r[16..24].try_into().unwrap());
            let symbol = u64::from_le_bytes(r[8..16].try_into().unwrap()) >> 32;
            let kind = match ty {
                13 => {
                    img.relative.push((off, addend));
                    continue;
                }
                0 => continue,
                1 => SymbolicKind::Abs32Lo,
                2 => SymbolicKind::Abs32Hi,
                3 => SymbolicKind::Abs64,
                6 => SymbolicKind::Abs32,
                t => {
                    img.unsupported_relocations.push(t);
                    continue;
                }
            };
            // The symbol: an object, function or kernel of this image, or an external one (STT_NOTYPE).
            let sym =
                file.dynamic_symbol_table().and_then(|t| t.symbol_by_index(object::SymbolIndex(symbol as usize)).ok());
            let target = match sym.map(|y| (y.elf_symbol().st_type(), y.address())) {
                Some((object::elf::STT_OBJECT | object::elf::STT_FUNC | 10, a)) => Some(a),
                Some((object::elf::STT_NOTYPE, _)) => None,
                _ => {
                    img.unsupported_relocations.push(ty);
                    continue;
                }
            };
            match (kind, target) {
                // A defined symbol's full address is load address + its value + addend: what a relative
                // relocation writes, which the translator also reads (function addresses, jump tables, GOT entries).
                (SymbolicKind::Abs64, Some(t)) => img.relative.push((off, (t as i64).wrapping_add(addend))),
                _ => img.symbolic.push(Symbolic { offset: off, kind, target, addend }),
            }
        }
    }
    // Stripped code objects can still expose globals through their dynamic symbol table.
    let dynamic_only = file.symbols().next().is_none();
    for y in file.symbols().chain(file.dynamic_symbols().filter(|_| dynamic_only)) {
        if y.is_definition()
            && let Ok(n) = y.name()
        {
            img.symbols.push((n.to_string(), y.address(), y.size()));
            if y.kind() == object::SymbolKind::Text {
                img.functions.push(y.address());
            }
        }
    }
    Ok(img)
}

/// The metadata map of the `NT_AMDGPU_METADATA` (32) notes named "AMDGPU". A code object linked from several (as
/// Tensile's are, one per kernel) has one note each: their `amdhsa.kernels` are joined, the first note's other keys
/// kept.
fn metadata(file: &object::File) -> Result<Value> {
    let mut maps = Vec::new();
    for s in file.sections().filter(|s| s.kind() == object::SectionKind::Note) {
        let d = s.data().map_err(|e| Error::Format(e.to_string()))?;
        let mut at = 0;
        while at + 12 <= d.len() {
            let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
            let (namesz, descsz, ty) = (u(at), u(at + 4), u(at + 8));
            let name = at + 12;
            let desc = name + namesz.next_multiple_of(4);
            if desc + descsz > d.len() {
                break;
            }
            if ty == 32 && &d[name..name + namesz] == b"AMDGPU\0" {
                maps.push(msgpack::parse(&d[desc..desc + descsz])?);
            }
            at = desc + descsz.next_multiple_of(4);
        }
    }
    let mut maps = maps.into_iter();
    let Some(Value::Map(mut first)) = maps.next() else {
        return Err(Error::Format("no AMDGPU metadata note".into()));
    };
    let kernels: Vec<Value> = std::iter::once(Value::Map(first.clone()))
        .chain(maps)
        .flat_map(|m| m.get("amdhsa.kernels").map(Value::as_array).unwrap_or_default().to_vec())
        .collect();
    first.retain(|(k, _)| k.as_str() != Some("amdhsa.kernels"));
    first.push((Value::Str("amdhsa.kernels".into()), Value::Array(kernels)));
    Ok(Value::Map(first))
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-loader/kernel.rs"]
mod tests;
