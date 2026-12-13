//! Code object readers, executables and their symbols, legacy code objects, and the AMD loader extension, as ROCr's
//! loader (`loader/executable.cpp`) gives them. Loading a code object for a GPU agent loads it as a HIP module on the
//! agent's device (`hipModuleLoadData`, which zlocm's HIP runtime translates); each kernel's 64-byte descriptor is
//! copied to page-locked host memory, whose address is the kernel object a dispatch packet names; variables are the
//! module's globals (`hipModuleGetGlobal`). Symbols of a code object loaded for an agent are agent symbols (code
//! object v2 and later), named as in the ELF (`name.kd` for kernels).

use crate::hip::{self, check};
use crate::runtime::{Agent, agent, bad_ptr, is_open};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Mutex;
use zlocm_hip_sys::{
    hipError_t, hipErrorNotSupported as HIP_ERROR_NOT_SUPPORTED, hipErrorOutOfMemory as HIP_ERROR_OUT_OF_MEMORY,
    hipFunction_t, hipModule_t,
};
use zlocm_hsa_sys::*;

/// A kernel a dispatch packet can name: its HIP function on its device and its descriptor's sizes.
pub struct Kernel {
    pub function: hipFunction_t,
    pub group_fixed: u32,
    pub kernarg_size: u32,
}

// SAFETY: a HIP function handle may be used from any thread.
unsafe impl Send for Kernel {}
unsafe impl Sync for Kernel {}

/// Kernel objects (descriptor addresses) and their kernels.
static KERNELS: Mutex<Vec<(u64, &'static Kernel)>> = Mutex::new(Vec::new());

/// The kernel of a kernel object.
pub fn kernel(object: u64) -> Option<&'static Kernel> {
    KERNELS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(o, _)| *o == object).map(|(_, k)| *k)
}

/// An ELF symbol of a code object.
#[derive(Clone, Debug)]
struct ElfSymbol {
    name: String,
    value: u64,
    size: u64,
    /// `STT_*`.
    ty: u8,
    /// `STB_*`.
    bind: u8,
    defined: bool,
    writable: bool,
    align: u64,
}

/// The symbols of an ELF64 file (its `.symtab`, else `.dynsym`), or `None` when it is not one.
fn elf_symbols(elf: &[u8]) -> Option<Vec<ElfSymbol>> {
    let u16_at = |o: usize| Some(u16::from_le_bytes(elf.get(o..o + 2)?.try_into().ok()?));
    let u32_at = |o: usize| Some(u32::from_le_bytes(elf.get(o..o + 4)?.try_into().ok()?));
    let u64_at = |o: usize| Some(u64::from_le_bytes(elf.get(o..o + 8)?.try_into().ok()?));
    if elf.get(0..4)? != b"\x7fELF" || *elf.get(4)? != 2 {
        return None;
    }
    let shoff = u64_at(0x28)? as usize;
    let shentsize = u16_at(0x3a)? as usize;
    let shnum = u16_at(0x3c)? as usize;
    let sec = |i: usize| shoff + i * shentsize;
    // (type, flags, offset, size, link, align, entsize)
    let header = |i: usize| -> Option<(u32, u64, usize, usize, usize, u64, usize)> {
        let s = sec(i);
        Some((
            u32_at(s + 4)?,
            u64_at(s + 8)?,
            u64_at(s + 0x18)? as usize,
            u64_at(s + 0x20)? as usize,
            u32_at(s + 0x28)? as usize,
            u64_at(s + 0x30)?,
            u64_at(s + 0x38)? as usize,
        ))
    };
    const SHT_SYMTAB: u32 = 2;
    const SHT_DYNSYM: u32 = 11;
    let table = (0..shnum)
        .find(|&i| header(i).is_some_and(|h| h.0 == SHT_SYMTAB))
        .or_else(|| (0..shnum).find(|&i| header(i).is_some_and(|h| h.0 == SHT_DYNSYM)))?;
    let (_, _, off, size, link, _, entsize) = header(table)?;
    let (_, _, stroff, strsize, _, _, _) = header(link)?;
    let strtab = elf.get(stroff..stroff + strsize)?;
    let mut out = Vec::new();
    for k in 1..size / entsize.max(24) {
        let e = off + k * entsize.max(24);
        let name_off = u32_at(e)? as usize;
        let info = *elf.get(e + 4)?;
        let shndx = u16_at(e + 6)? as usize;
        let name = strtab.get(name_off..)?.split(|&b| b == 0).next()?;
        let (writable, align) = if shndx != 0 && shndx < shnum {
            let h = header(shndx)?;
            (h.1 & 1 != 0, h.5)
        } else {
            (false, 0)
        };
        out.push(ElfSymbol {
            name: String::from_utf8_lossy(name).into_owned(),
            value: u64_at(e + 8)?,
            size: u64_at(e + 16)?,
            ty: info & 0xf,
            bind: info >> 4,
            defined: shndx != 0,
            writable,
            align,
        });
    }
    Some(out)
}

const STT_OBJECT: u8 = 1;
const STB_LOCAL: u8 = 0;

/// The symbols ROCr loads from a code object: its non-local kernel descriptors and variables.
fn loadable(elf: &[u8]) -> Vec<ElfSymbol> {
    elf_symbols(elf)
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.bind != STB_LOCAL && s.ty == STT_OBJECT && !s.name.is_empty())
        .collect()
}

/// The bytes of a code object at a virtual address.
fn bytes_at(elf: &[u8], vaddr: u64, len: usize) -> Option<Vec<u8>> {
    let img = zlocm_loader::kernel::image(elf).ok()?;
    let (base, data) = img.segments.iter().find(|(v, d)| *v <= vaddr && vaddr + len as u64 <= v + d.len() as u64)?;
    let at = (vaddr - base) as usize;
    Some(data[at..at + len].to_vec())
}

/// A code object reader: the code object's bytes, and the file it came from (`-1`: memory).
pub struct Reader {
    elf: Vec<u8>,
    fd: c_int,
    offset: usize,
}

static READERS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn reader_of(r: hsa_code_object_reader_t) -> Option<&'static Reader> {
    let list = READERS.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: a listed handle is the address of a leaked `Reader`.
    list.contains(&(r.handle as usize)).then(|| unsafe { &*(r.handle as *const Reader) })
}

fn new_reader(elf: Vec<u8>, fd: c_int, offset: usize, out: *mut hsa_code_object_reader_t) -> hsa_status_t {
    let r = Box::into_raw(Box::new(Reader { elf, fd, offset }));
    READERS.lock().unwrap_or_else(|e| e.into_inner()).push(r as usize);
    // SAFETY: the caller checked `out`.
    unsafe { (*out).handle = r as u64 };
    HSA_STATUS_SUCCESS
}

/// Reads `size` bytes (0: to the end) of a file from `offset`.
fn read_file(fd: c_int, offset: usize, size: usize) -> Option<Vec<u8>> {
    use std::os::fd::BorrowedFd;
    use std::os::unix::fs::FileExt;
    if fd < 0 {
        return None;
    }
    // SAFETY: the program's open file, borrowed for the call.
    let fd = unsafe { BorrowedFd::borrow_raw(fd) };
    let file = std::fs::File::from(fd.try_clone_to_owned().ok()?);
    let len = file.metadata().ok()?.len() as usize;
    let size = if size == 0 { len.checked_sub(offset)? } else { size };
    let mut buf = vec![0; size];
    file.read_exact_at(&mut buf, offset as u64).ok()?;
    Some(buf)
}

pub unsafe fn hsa_code_object_reader_create_from_file(
    file: hsa_file_t,
    code_object_reader: *mut hsa_code_object_reader_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(code_object_reader);
    match read_file(file, 0, 0) {
        Some(elf) if !elf.is_empty() => new_reader(elf, file, 0, code_object_reader),
        _ => HSA_STATUS_ERROR_INVALID_FILE,
    }
}

pub unsafe fn hsa_code_object_reader_create_from_memory(
    code_object: *const c_void,
    size: usize,
    code_object_reader: *mut hsa_code_object_reader_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(code_object, code_object_reader);
    if size == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's `size` bytes.
    let elf = unsafe { std::slice::from_raw_parts(code_object.cast::<u8>(), size) }.to_vec();
    new_reader(elf, -1, code_object as usize, code_object_reader)
}

pub fn hsa_code_object_reader_destroy(code_object_reader: hsa_code_object_reader_t) -> hsa_status_t {
    is_open!();
    let mut list = READERS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = list.iter().position(|&r| r as u64 == code_object_reader.handle) else {
        return HSA_STATUS_ERROR_INVALID_CODE_OBJECT_READER;
    };
    list.remove(i);
    // SAFETY: the reader's own box, no longer listed.
    drop(unsafe { Box::from_raw(code_object_reader.handle as *mut Reader) });
    HSA_STATUS_SUCCESS
}

/// A symbol of an executable.
pub struct Symbol {
    exe: u64,
    name: String,
    kernel: bool,
    agent: hsa_agent_t,
    /// The kernel object or the variable's device address.
    address: u64,
    size: u32,
    align: u32,
    kernarg_size: u32,
    group: u32,
    private: u32,
    dynamic_stack: bool,
    wave: u32,
    constant: bool,
    /// Defined by the program (`hsa_executable_*_variable_define`) rather than loaded.
    program: bool,
}

/// A code object loaded into an executable.
pub struct Loaded {
    exe: u64,
    agent: hsa_agent_t,
    elf: Vec<u8>,
    fd: c_int,
    offset: usize,
    module: usize,
    device: Option<c_int>,
    layout: Option<ImageLayout>,
    host_image: Mutex<Option<(u64, Box<[u8]>)>>,
}

/// ROCr combines the loadable segments of a V2+ agent code object into a single allocation.
struct ImageLayout {
    first: u64,
    end: u64,
    storage_offset: usize,
}

impl ImageLayout {
    fn from_elf(elf: &[u8]) -> Option<Self> {
        let image = zlocm_loader::kernel::image(elf).ok()?;
        let first = image.segments.iter().map(|(addr, _)| *addr).min()?;
        let storage_offset = first_load_storage_offset(elf, first)?;
        (image.size > first).then_some(Self { first, end: image.size, storage_offset })
    }
}

/// The file offset of the first mapped segment, relative to the ELF storage buffer.
fn first_load_storage_offset(elf: &[u8], first: u64) -> Option<usize> {
    let word = |b: &[u8], offset: usize| Some(u64::from_le_bytes(b.get(offset..offset + 8)?.try_into().ok()?));
    let half = |offset: usize| Some(u16::from_le_bytes(elf.get(offset..offset + 2)?.try_into().ok()?) as usize);
    let phoff = usize::try_from(word(elf, 0x20)?).ok()?;
    let (entry, count) = (half(0x36)?, half(0x38)?);
    if entry < 56 {
        return None;
    }
    let table = elf.get(phoff..phoff.checked_add(entry.checked_mul(count)?)?)?;
    let load = 1u32.to_le_bytes();
    let header = table.chunks_exact(entry).find(|ph| ph[..4] == load && word(ph, 16) == Some(first))?;
    usize::try_from(word(header, 8)?).ok()
}

impl Loaded {
    /// Gets the allocation origin without loading unrelated images during an address search.
    fn origin(&self, load: bool, host: &mut [u8]) -> Result<u64, hsa_status_t> {
        let device = self.device.ok_or(HSA_STATUS_ERROR_NOT_SUPPORTED)?;
        let module = self.module as hipModule_t;
        let status = |e: hipError_t| match e {
            HIP_ERROR_NOT_SUPPORTED => HSA_STATUS_ERROR_NOT_SUPPORTED,
            HIP_ERROR_OUT_OF_MEMORY => HSA_STATUS_ERROR_OUT_OF_RESOURCES,
            _ => HSA_STATUS_ERROR_INVALID_CODE_OBJECT,
        };
        if load {
            return hip::on_device(device, |hip| hip.module_code_image(module, device, true, host))
                .and_then(|result| result)
                .map_err(status);
        }
        hip::hip()
            .map_err(|_| HSA_STATUS_ERROR_NOT_SUPPORTED)?
            .module_code_image(module, device, false, host)
            .map_err(status)
    }

    fn host_address(&self, origin: u64, offset: usize) -> Result<*const c_void, hsa_status_t> {
        let layout = self.layout.as_ref().ok_or(HSA_STATUS_ERROR_INVALID_ARGUMENT)?;
        let mut image = self.host_image.lock().unwrap_or_else(|e| e.into_inner());
        if image.as_ref().is_none_or(|(base, _)| *base != origin) {
            let len = usize::try_from(layout.end).map_err(|_| HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(len).map_err(|_| HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
            bytes.resize(len, 0);
            let base = self.origin(true, &mut bytes)?;
            if base != origin {
                return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
            }
            *image = Some((base, bytes.into_boxed_slice()));
        }
        image
            .as_ref()
            .and_then(|(_, bytes)| bytes.get(offset))
            .map(|byte| std::ptr::from_ref(byte).cast())
            .ok_or(HSA_STATUS_ERROR_INVALID_ARGUMENT)
    }
}

/// An executable.
pub struct Executable {
    profile: hsa_profile_t,
    rounding: hsa_default_float_rounding_mode_t,
    state: Mutex<hsa_executable_state_t>,
    symbols: Mutex<Vec<&'static Symbol>>,
    loaded: Mutex<Vec<&'static Loaded>>,
}

static EXECUTABLES: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn exe_of(e: hsa_executable_t) -> Option<&'static Executable> {
    let list = EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: a listed handle is the address of a leaked `Executable`.
    list.contains(&(e.handle as usize)).then(|| unsafe { &*(e.handle as *const Executable) })
}

macro_rules! exe {
    ($e:expr) => {
        match exe_of($e) {
            Some(x) => x,
            None => return HSA_STATUS_ERROR_INVALID_EXECUTABLE,
        }
    };
}

fn symbol_of(s: hsa_executable_symbol_t) -> Option<&'static Symbol> {
    let list = EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    list.iter()
        // SAFETY: listed executables.
        .flat_map(|&e| unsafe { &*(e as *const Executable) }.symbols.lock().unwrap_or_else(|e| e.into_inner()).clone())
        .find(|y| *y as *const Symbol as u64 == s.handle)
}

/// As ROCr's (`hsa.cpp`): an executable of the default rounding mode (`hsa_executable_create_alt`), frozen when
/// `executable_state` asks it.
pub unsafe fn hsa_executable_create(
    profile: hsa_profile_t,
    executable_state: hsa_executable_state_t,
    options: *const c_char,
    executable: *mut hsa_executable_t,
) -> hsa_status_t {
    is_open!();
    if profile > HSA_PROFILE_FULL
        || !matches!(executable_state, HSA_EXECUTABLE_STATE_FROZEN | HSA_EXECUTABLE_STATE_UNFROZEN)
    {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    bad_ptr!(executable);
    // SAFETY: the caller's arguments.
    let s = unsafe { hsa_executable_create_alt(profile, HSA_DEFAULT_FLOAT_ROUNDING_MODE_DEFAULT, options, executable) };
    if s == HSA_STATUS_SUCCESS && executable_state == HSA_EXECUTABLE_STATE_FROZEN {
        // SAFETY: just created.
        unsafe { hsa_executable_freeze(*executable, std::ptr::null()) };
    }
    s
}

pub unsafe fn hsa_executable_create_alt(
    profile: hsa_profile_t,
    default_float_rounding_mode: hsa_default_float_rounding_mode_t,
    options: *const c_char,
    executable: *mut hsa_executable_t,
) -> hsa_status_t {
    let _ = options;
    is_open!();
    if profile > HSA_PROFILE_FULL || default_float_rounding_mode > HSA_DEFAULT_FLOAT_ROUNDING_MODE_NEAR {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    bad_ptr!(executable);
    let e = Box::into_raw(Box::new(Executable {
        profile,
        rounding: default_float_rounding_mode,
        state: Mutex::new(HSA_EXECUTABLE_STATE_UNFROZEN),
        symbols: Mutex::new(Vec::new()),
        loaded: Mutex::new(Vec::new()),
    }));
    EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner()).push(e as usize);
    // SAFETY: checked not null.
    unsafe { (*executable).handle = e as u64 };
    HSA_STATUS_SUCCESS
}

pub fn hsa_executable_destroy(executable: hsa_executable_t) -> hsa_status_t {
    is_open!();
    let e = exe!(executable);
    EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner()).retain(|&x| x as u64 != executable.handle);
    let symbols = std::mem::take(&mut *e.symbols.lock().unwrap_or_else(|e| e.into_inner()));
    let mut kernels = KERNELS.lock().unwrap_or_else(|e| e.into_inner());
    for s in &symbols {
        if s.kernel && !s.program {
            kernels.retain(|(o, _)| *o != s.address);
            if let Ok(h) = hip::hip() {
                // SAFETY: the kernel object's page-locked memory of `load`.
                unsafe { (h.hipHostFree)(s.address as *mut c_void) };
            }
        }
    }
    drop(kernels);
    for l in std::mem::take(&mut *e.loaded.lock().unwrap_or_else(|e| e.into_inner())) {
        if l.module != 0
            && let Some(d) = l.device
        {
            // SAFETY: the module this executable loaded.
            let _ = hip::on_device(d, |h| unsafe { (h.hipModuleUnload)(l.module as hipModule_t) });
        }
        l.host_image.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
    HSA_STATUS_SUCCESS
}

/// Loads a code object into an executable for an agent (none: a program code object).
fn load(
    e: &'static Executable,
    exe: u64,
    agent: hsa_agent_t,
    elf: Vec<u8>,
    fd: c_int,
    offset: usize,
) -> Result<&'static Loaded, hsa_status_t> {
    if *e.state.lock().unwrap_or_else(|e| e.into_inner()) == HSA_EXECUTABLE_STATE_FROZEN {
        return Err(HSA_STATUS_ERROR_FROZEN_EXECUTABLE);
    }
    let Some((code_isa, generic)) = crate::isa::of_code_object(&elf) else {
        return Err(HSA_STATUS_ERROR_INVALID_CODE_OBJECT);
    };
    if e.profile != HSA_PROFILE_FULL && e.profile != HSA_PROFILE_BASE {
        return Err(HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
    }
    let a = if agent.handle == 0 { None } else { Some(Agent::of(agent).ok_or(HSA_STATUS_ERROR_INVALID_AGENT)?) };
    if let Some(a) = a {
        match a.isa {
            Some(agent_isa) if crate::isa::compatible(code_isa, agent_isa, generic) => {}
            _ => return Err(HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS),
        }
    }
    let syms = loadable(&elf);
    // Duplicate definitions, as `LoadDefinitionSymbol` checks them.
    {
        let have = e.symbols.lock().unwrap_or_else(|e| e.into_inner());
        if syms
            .iter()
            .filter(|s| s.defined)
            .any(|s| have.iter().any(|h| h.name == s.name && h.agent.handle == agent.handle))
        {
            return Err(HSA_STATUS_ERROR_VARIABLE_ALREADY_DEFINED);
        }
    }
    let device = a.and_then(|a| a.device());
    let mut module: hipModule_t = std::ptr::null_mut();
    if let Some(d) = device {
        hip::on_device(d, |h| {
            // SAFETY: a code object's bytes, alive for the call; HIP copies what it keeps.
            check(unsafe { (h.hipModuleLoadData)(&mut module, elf.as_ptr().cast()) })
        })
        .and_then(|r| r)
        .map_err(|_| HSA_STATUS_ERROR_INVALID_CODE_OBJECT)?;
    }
    let kernels = zlocm_loader::kernel::kernels(&elf).unwrap_or_default();
    let h = hip::hip().map_err(|_| HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
    let mut made = Vec::new();
    for s in syms.iter().filter(|s| s.defined) {
        let mut y = Symbol {
            exe,
            name: s.name.clone(),
            kernel: false,
            agent,
            address: 0,
            size: s.size as u32,
            align: s.align.max(1) as u32,
            kernarg_size: 0,
            group: 0,
            private: 0,
            dynamic_stack: false,
            wave: 64,
            constant: !s.writable,
            program: false,
        };
        if let Some(base) = s.name.strip_suffix(".kd") {
            let Some(kd) = bytes_at(&elf, s.value, 64) else { return Err(HSA_STATUS_ERROR_INVALID_CODE_OBJECT) };
            let d = zlocm_loader::kernel::Descriptor::parse(&kd).map_err(|_| HSA_STATUS_ERROR_INVALID_CODE_OBJECT)?;
            y.kernel = true;
            y.size = 64;
            y.align = 64;
            y.kernarg_size = d.kernarg_size;
            y.group = d.group_segment_fixed_size;
            y.private = d.private_segment_fixed_size;
            // KERNEL_CODE_PROPERTY_USES_DYNAMIC_STACK (bit 11).
            y.dynamic_stack = d.kernel_code_properties >> 11 & 1 != 0;
            y.wave = if d.wavefront_size32() { 32 } else { 64 };
            let kernarg_size =
                kernels.iter().find(|k| k.name == base).map(|k| k.kernarg_size).unwrap_or(d.kernarg_size);
            // The kernel object: the descriptor in page-locked host memory, readable by kernels too.
            let mut p: *mut c_void = std::ptr::null_mut();
            // SAFETY: a valid out-pointer.
            check(unsafe { (h.hipHostMalloc)(&mut p, 64, 0) }).map_err(|_| HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
            // SAFETY: 64 bytes of fresh memory.
            unsafe { std::ptr::copy_nonoverlapping(kd.as_ptr(), p.cast::<u8>(), 64) };
            y.address = p as u64;
            if let Some(dev) = device {
                let name = std::ffi::CString::new(base).map_err(|_| HSA_STATUS_ERROR_INVALID_CODE_OBJECT)?;
                let mut f: hipFunction_t = std::ptr::null_mut();
                hip::on_device(dev, |h| {
                    // SAFETY: the module just loaded and a C string.
                    check(unsafe { (h.hipModuleGetFunction)(&mut f, module, name.as_ptr()) })
                })
                .and_then(|r| r)
                .map_err(|_| HSA_STATUS_ERROR_INVALID_CODE_OBJECT)?;
                let k: &'static Kernel = Box::leak(Box::new(Kernel {
                    function: f,
                    group_fixed: d.group_segment_fixed_size,
                    kernarg_size: kernarg_size.max(d.kernarg_size),
                }));
                KERNELS.lock().unwrap_or_else(|e| e.into_inner()).push((y.address, k));
            }
        } else if let Some(dev) = device {
            let name = std::ffi::CString::new(s.name.as_str()).map_err(|_| HSA_STATUS_ERROR_INVALID_CODE_OBJECT)?;
            let (mut dptr, mut size): (zlocm_hip_sys::hipDeviceptr_t, usize) = (std::ptr::null_mut(), 0);
            let r = hip::on_device(dev, |h| {
                // SAFETY: the module just loaded, a C string and valid out-pointers.
                check(unsafe { (h.hipModuleGetGlobal)(&mut dptr, &mut size, module, name.as_ptr()) })
            });
            if matches!(r, Ok(Ok(()))) {
                y.address = dptr as u64;
                y.size = size as u32;
            }
        }
        made.push(&*Box::leak(Box::new(y)));
    }
    let layout = ImageLayout::from_elf(&elf);
    e.symbols.lock().unwrap_or_else(|e| e.into_inner()).extend(made);
    let l: &'static Loaded = Box::leak(Box::new(Loaded {
        exe,
        agent,
        elf,
        fd,
        offset,
        module: module as usize,
        device,
        layout,
        host_image: Mutex::default(),
    }));
    e.loaded.lock().unwrap_or_else(|e| e.into_inner()).push(l);
    Ok(l)
}

pub unsafe fn hsa_executable_load_agent_code_object(
    executable: hsa_executable_t,
    agent: hsa_agent_t,
    code_object_reader: hsa_code_object_reader_t,
    options: *const c_char,
    loaded_code_object: *mut hsa_loaded_code_object_t,
) -> hsa_status_t {
    let _ = options;
    is_open!();
    let e = exe!(executable);
    let _ = agent!(agent);
    let Some(r) = reader_of(code_object_reader) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT_READER };
    match load(e, executable.handle, agent, r.elf.clone(), r.fd, r.offset) {
        Ok(l) => {
            if !loaded_code_object.is_null() {
                // SAFETY: checked not null.
                unsafe { (*loaded_code_object).handle = l as *const Loaded as u64 };
            }
            HSA_STATUS_SUCCESS
        }
        Err(s) => s,
    }
}

pub unsafe fn hsa_executable_load_program_code_object(
    executable: hsa_executable_t,
    code_object_reader: hsa_code_object_reader_t,
    options: *const c_char,
    loaded_code_object: *mut hsa_loaded_code_object_t,
) -> hsa_status_t {
    let _ = options;
    is_open!();
    let e = exe!(executable);
    let Some(r) = reader_of(code_object_reader) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT_READER };
    match load(e, executable.handle, hsa_agent_t { handle: 0 }, r.elf.clone(), r.fd, r.offset) {
        Ok(l) => {
            if !loaded_code_object.is_null() {
                // SAFETY: checked not null.
                unsafe { (*loaded_code_object).handle = l as *const Loaded as u64 };
            }
            HSA_STATUS_SUCCESS
        }
        Err(s) => s,
    }
}

/// Legacy code objects: a copy of the ELF bytes, the handle its address.
static CODE_OBJECTS: Mutex<Vec<(u64, usize)>> = Mutex::new(Vec::new());

fn code_object_of(c: hsa_code_object_t) -> Option<&'static [u8]> {
    let list = CODE_OBJECTS.lock().unwrap_or_else(|e| e.into_inner());
    let &(addr, len) = list.iter().find(|(a, _)| *a == c.handle)?;
    // SAFETY: a leaked copy of `len` bytes.
    Some(unsafe { std::slice::from_raw_parts(addr as *const u8, len) })
}

pub unsafe fn hsa_executable_load_code_object(
    executable: hsa_executable_t,
    agent: hsa_agent_t,
    code_object: hsa_code_object_t,
    options: *const c_char,
) -> hsa_status_t {
    let _ = options;
    is_open!();
    let e = exe!(executable);
    let Some(elf) = code_object_of(code_object) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
    match load(e, executable.handle, agent, elf.to_vec(), -1, 0) {
        Ok(_) => HSA_STATUS_SUCCESS,
        Err(s) => s,
    }
}

pub unsafe fn hsa_executable_freeze(executable: hsa_executable_t, options: *const c_char) -> hsa_status_t {
    let _ = options;
    is_open!();
    let e = exe!(executable);
    let mut s = e.state.lock().unwrap_or_else(|e| e.into_inner());
    if *s == HSA_EXECUTABLE_STATE_FROZEN {
        return HSA_STATUS_ERROR_FROZEN_EXECUTABLE;
    }
    *s = HSA_EXECUTABLE_STATE_FROZEN;
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_executable_get_info(
    executable: hsa_executable_t,
    attribute: hsa_executable_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let e = exe!(executable);
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_EXECUTABLE_INFO_PROFILE => *value.cast::<u32>() = e.profile,
            HSA_EXECUTABLE_INFO_STATE => *value.cast::<u32>() = *e.state.lock().unwrap_or_else(|e| e.into_inner()),
            HSA_EXECUTABLE_INFO_DEFAULT_FLOAT_ROUNDING_MODE => *value.cast::<u32>() = e.rounding,
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

/// Defines a variable of the program (`agent` none) or of an agent.
unsafe fn define(
    executable: hsa_executable_t,
    agent: hsa_agent_t,
    name: *const c_char,
    address: *mut c_void,
    constant: bool,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(name);
    let e = exe!(executable);
    if *e.state.lock().unwrap_or_else(|e| e.into_inner()) == HSA_EXECUTABLE_STATE_FROZEN {
        return HSA_STATUS_ERROR_FROZEN_EXECUTABLE;
    }
    // SAFETY: a C string.
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned();
    let mut syms = e.symbols.lock().unwrap_or_else(|e| e.into_inner());
    if syms.iter().any(|s| s.name == name && s.agent.handle == agent.handle) {
        return HSA_STATUS_ERROR_VARIABLE_ALREADY_DEFINED;
    }
    syms.push(Box::leak(Box::new(Symbol {
        exe: executable.handle,
        name,
        kernel: false,
        agent,
        address: address as u64,
        size: 0,
        align: 0,
        kernarg_size: 0,
        group: 0,
        private: 0,
        dynamic_stack: false,
        wave: 64,
        constant,
        program: true,
    })));
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_executable_global_variable_define(
    executable: hsa_executable_t,
    variable_name: *const c_char,
    address: *mut c_void,
) -> hsa_status_t {
    // SAFETY: the caller's arguments.
    unsafe { define(executable, hsa_agent_t { handle: 0 }, variable_name, address, false) }
}

pub unsafe fn hsa_executable_agent_global_variable_define(
    executable: hsa_executable_t,
    agent: hsa_agent_t,
    variable_name: *const c_char,
    address: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let _ = agent!(agent);
    // SAFETY: the caller's arguments.
    unsafe { define(executable, agent, variable_name, address, false) }
}

pub unsafe fn hsa_executable_readonly_variable_define(
    executable: hsa_executable_t,
    agent: hsa_agent_t,
    variable_name: *const c_char,
    address: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let _ = agent!(agent);
    // SAFETY: the caller's arguments.
    unsafe { define(executable, agent, variable_name, address, true) }
}

pub unsafe fn hsa_executable_validate(executable: hsa_executable_t, result: *mut u32) -> hsa_status_t {
    is_open!();
    bad_ptr!(result);
    let _ = exe!(executable);
    // SAFETY: checked not null.
    unsafe { *result = 0 };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_executable_validate_alt(
    executable: hsa_executable_t,
    options: *const c_char,
    result: *mut u32,
) -> hsa_status_t {
    let _ = options;
    // SAFETY: the caller's arguments.
    unsafe { hsa_executable_validate(executable, result) }
}

fn find(e: &Executable, name: &str, agent: Option<hsa_agent_t>) -> Option<&'static Symbol> {
    let syms = e.symbols.lock().unwrap_or_else(|e| e.into_inner());
    match agent {
        Some(a) => syms.iter().copied().find(|s| s.name == name && s.agent.handle == a.handle),
        None => syms.iter().copied().find(|s| s.name == name && s.agent.handle == 0),
    }
}

pub unsafe fn hsa_executable_get_symbol(
    executable: hsa_executable_t,
    module_name: *const c_char,
    symbol_name: *const c_char,
    agent: hsa_agent_t,
    call_convention: i32,
    symbol: *mut hsa_executable_symbol_t,
) -> hsa_status_t {
    let _ = call_convention;
    is_open!();
    bad_ptr!(symbol_name, symbol);
    let e = exe!(executable);
    // SAFETY: C strings.
    let mut name = unsafe { CStr::from_ptr(symbol_name) }.to_string_lossy().into_owned();
    if !module_name.is_null() {
        // SAFETY: as above.
        let m = unsafe { CStr::from_ptr(module_name) }.to_string_lossy();
        if !m.is_empty() {
            name = format!("{m}::{name}");
        }
    }
    let found = find(e, &name, Some(agent)).or_else(|| find(e, &name, None));
    match found {
        Some(s) => {
            // SAFETY: checked not null.
            unsafe { (*symbol).handle = s as *const Symbol as u64 };
            HSA_STATUS_SUCCESS
        }
        None => HSA_STATUS_ERROR_INVALID_SYMBOL_NAME,
    }
}

pub unsafe fn hsa_executable_get_symbol_by_name(
    executable: hsa_executable_t,
    symbol_name: *const c_char,
    agent: *const hsa_agent_t,
    symbol: *mut hsa_executable_symbol_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(symbol_name, symbol);
    let e = exe!(executable);
    // SAFETY: a C string.
    let name = unsafe { CStr::from_ptr(symbol_name) }.to_string_lossy();
    // SAFETY: the caller's agent, if any.
    let agent = unsafe { agent.as_ref() }.copied();
    match find(e, &name, agent) {
        Some(s) => {
            // SAFETY: checked not null.
            unsafe { (*symbol).handle = s as *const Symbol as u64 };
            HSA_STATUS_SUCCESS
        }
        None => HSA_STATUS_ERROR_INVALID_SYMBOL_NAME,
    }
}

pub unsafe fn hsa_executable_symbol_get_info(
    executable_symbol: hsa_executable_symbol_t,
    attribute: hsa_executable_symbol_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let Some(s) = symbol_of(executable_symbol) else { return HSA_STATUS_ERROR_INVALID_EXECUTABLE_SYMBOL };
    // SAFETY: the caller's value.
    if unsafe { symbol_info(s, attribute, value, true) } {
        HSA_STATUS_SUCCESS
    } else {
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    }
}

/// `KernelSymbol::GetInfo` / `VariableSymbol::GetInfo` / `SymbolImpl::GetInfo`; `false` for an attribute the
/// symbol does not answer. `loaded`: whether addresses and the agent are known.
unsafe fn symbol_info(s: &Symbol, attribute: u32, value: *mut c_void, loaded: bool) -> bool {
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        let u32v = value.cast::<u32>();
        match attribute {
            HSA_EXECUTABLE_SYMBOL_INFO_TYPE => {
                *u32v = if s.kernel { HSA_SYMBOL_KIND_KERNEL } else { HSA_SYMBOL_KIND_VARIABLE }
            }
            HSA_EXECUTABLE_SYMBOL_INFO_NAME_LENGTH => *u32v = s.name.len() as u32,
            HSA_EXECUTABLE_SYMBOL_INFO_NAME => {
                std::ptr::copy_nonoverlapping(s.name.as_ptr(), value.cast::<u8>(), s.name.len())
            }
            HSA_EXECUTABLE_SYMBOL_INFO_MODULE_NAME_LENGTH => *u32v = 0,
            HSA_EXECUTABLE_SYMBOL_INFO_MODULE_NAME => {}
            HSA_EXECUTABLE_SYMBOL_INFO_LINKAGE => *u32v = HSA_SYMBOL_LINKAGE_PROGRAM,
            HSA_EXECUTABLE_SYMBOL_INFO_IS_DEFINITION => *value.cast::<bool>() = true,
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_CALL_CONVENTION => *u32v = 0,
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT | HSA_EXECUTABLE_SYMBOL_INFO_VARIABLE_ADDRESS => {
                if !loaded {
                    return false;
                }
                *value.cast::<u64>() = s.address
            }
            HSA_EXECUTABLE_SYMBOL_INFO_AGENT => {
                if !loaded {
                    return false;
                }
                *value.cast::<hsa_agent_t>() = s.agent
            }
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_KERNARG_SEGMENT_SIZE if s.kernel => *u32v = s.kernarg_size,
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_KERNARG_SEGMENT_ALIGNMENT if s.kernel => *u32v = 16,
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_GROUP_SEGMENT_SIZE if s.kernel => *u32v = s.group,
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_PRIVATE_SEGMENT_SIZE if s.kernel => *u32v = s.private,
            HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_DYNAMIC_CALLSTACK if s.kernel => *value.cast::<bool>() = s.dynamic_stack,
            HSA_CODE_SYMBOL_INFO_KERNEL_WAVEFRONT_SIZE if s.kernel => *u32v = s.wave,
            HSA_EXT_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT_SIZE if s.kernel => *u32v = s.size,
            HSA_EXT_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT_ALIGN if s.kernel => *u32v = s.align,
            HSA_EXECUTABLE_SYMBOL_INFO_VARIABLE_ALLOCATION if !s.kernel => {
                *u32v =
                    if s.agent.handle == 0 { HSA_VARIABLE_ALLOCATION_PROGRAM } else { HSA_VARIABLE_ALLOCATION_AGENT }
            }
            HSA_EXECUTABLE_SYMBOL_INFO_VARIABLE_SEGMENT if !s.kernel => *u32v = HSA_VARIABLE_SEGMENT_GLOBAL,
            HSA_EXECUTABLE_SYMBOL_INFO_VARIABLE_ALIGNMENT if !s.kernel => *u32v = s.align,
            HSA_EXECUTABLE_SYMBOL_INFO_VARIABLE_SIZE if !s.kernel => *u32v = s.size,
            HSA_EXECUTABLE_SYMBOL_INFO_VARIABLE_IS_CONST if !s.kernel => *value.cast::<bool>() = s.constant,
            _ => return false,
        }
    }
    true
}

type SymbolCallback = unsafe extern "C" fn(hsa_executable_t, hsa_executable_symbol_t, *mut c_void) -> hsa_status_t;

fn each_symbol(
    e: &Executable,
    filter: impl Fn(&Symbol) -> bool,
    mut f: impl FnMut(&'static Symbol) -> hsa_status_t,
) -> hsa_status_t {
    let syms = e.symbols.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for s in syms.into_iter().filter(|s| filter(s)) {
        let r = f(s);
        if r != HSA_STATUS_SUCCESS {
            return r;
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_executable_iterate_symbols(
    executable: hsa_executable_t,
    callback: Option<SymbolCallback>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let e = exe!(executable);
    // SAFETY: the program's callback with its data.
    each_symbol(
        e,
        |_| true,
        |s| unsafe { cb(executable, hsa_executable_symbol_t { handle: s as *const Symbol as u64 }, data) },
    )
}

pub unsafe fn hsa_executable_iterate_program_symbols(
    executable: hsa_executable_t,
    callback: Option<SymbolCallback>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let e = exe!(executable);
    each_symbol(
        e,
        |s| s.agent.handle == 0,
        // SAFETY: the program's callback with its data.
        |s| unsafe { cb(executable, hsa_executable_symbol_t { handle: s as *const Symbol as u64 }, data) },
    )
}

pub unsafe fn hsa_executable_iterate_agent_symbols(
    executable: hsa_executable_t,
    agent: hsa_agent_t,
    callback: Option<
        unsafe extern "C" fn(hsa_executable_t, hsa_agent_t, hsa_executable_symbol_t, *mut c_void) -> hsa_status_t,
    >,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let e = exe!(executable);
    let _ = agent!(agent);
    each_symbol(
        e,
        |s| s.agent.handle == agent.handle,
        // SAFETY: the program's callback with its data.
        |s| unsafe { cb(executable, agent, hsa_executable_symbol_t { handle: s as *const Symbol as u64 }, data) },
    )
}

// Legacy code objects.

pub unsafe fn hsa_code_object_deserialize(
    serialized_code_object: *mut c_void,
    serialized_code_object_size: usize,
    options: *const c_char,
    code_object: *mut hsa_code_object_t,
) -> hsa_status_t {
    let _ = options;
    is_open!();
    bad_ptr!(serialized_code_object, code_object);
    if serialized_code_object_size == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's bytes.
    let bytes = unsafe { std::slice::from_raw_parts(serialized_code_object.cast::<u8>(), serialized_code_object_size) };
    if elf_symbols(bytes).is_none() {
        return HSA_STATUS_ERROR_INVALID_CODE_OBJECT;
    }
    let copy: &'static mut [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
    CODE_OBJECTS.lock().unwrap_or_else(|e| e.into_inner()).push((copy.as_ptr() as u64, copy.len()));
    // SAFETY: checked not null.
    unsafe { (*code_object).handle = copy.as_ptr() as u64 };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_code_object_serialize(
    code_object: hsa_code_object_t,
    alloc_callback: Option<unsafe extern "C" fn(usize, hsa_callback_data_t, *mut *mut c_void) -> hsa_status_t>,
    callback_data: hsa_callback_data_t,
    options: *const c_char,
    serialized_code_object: *mut *mut c_void,
    serialized_code_object_size: *mut usize,
) -> hsa_status_t {
    let _ = options;
    is_open!();
    bad_ptr!(serialized_code_object, serialized_code_object_size);
    let Some(alloc) = alloc_callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let Some(elf) = code_object_of(code_object) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
    let mut p: *mut c_void = std::ptr::null_mut();
    // SAFETY: the program's allocator.
    let s = unsafe { alloc(elf.len(), callback_data, &mut p) };
    if s != HSA_STATUS_SUCCESS || p.is_null() {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    }
    // SAFETY: the program's `elf.len()` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(elf.as_ptr(), p.cast::<u8>(), elf.len());
        *serialized_code_object = p;
        *serialized_code_object_size = elf.len();
    }
    HSA_STATUS_SUCCESS
}

pub fn hsa_code_object_destroy(code_object: hsa_code_object_t) -> hsa_status_t {
    is_open!();
    let mut list = CODE_OBJECTS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = list.iter().position(|(a, _)| *a == code_object.handle) else {
        return HSA_STATUS_ERROR_INVALID_CODE_OBJECT;
    };
    let (addr, len) = list.remove(i);
    // SAFETY: the leaked copy of `deserialize`, no longer listed.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(addr as *mut u8, len)) });
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_code_object_get_info(
    code_object: hsa_code_object_t,
    attribute: hsa_code_object_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let Some(elf) = code_object_of(code_object) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_CODE_OBJECT_INFO_VERSION => {
                // The code object's ABI version (EI_ABIVERSION + 2 for HSA ABIs 1..), as a 64-byte string.
                let v = elf.get(8).map(|&a| a as u32 + 2).unwrap_or(0);
                let s = format!("{v}");
                std::ptr::write_bytes(value.cast::<u8>(), 0, 64);
                std::ptr::copy_nonoverlapping(s.as_ptr(), value.cast::<u8>(), s.len());
            }
            HSA_CODE_OBJECT_INFO_TYPE => *value.cast::<u32>() = HSA_CODE_OBJECT_TYPE_PROGRAM,
            HSA_CODE_OBJECT_INFO_ISA => match crate::isa::of_code_object(elf) {
                Some((i, _)) => (*value.cast::<hsa_isa_t>()).handle = i as *const crate::isa::Isa as u64,
                None => return HSA_STATUS_ERROR_INVALID_ISA,
            },
            HSA_CODE_OBJECT_INFO_MACHINE_MODEL => *value.cast::<u32>() = HSA_MACHINE_MODEL_LARGE,
            HSA_CODE_OBJECT_INFO_PROFILE => *value.cast::<u32>() = HSA_PROFILE_FULL,
            HSA_CODE_OBJECT_INFO_DEFAULT_FLOAT_ROUNDING_MODE => {
                *value.cast::<u32>() = HSA_DEFAULT_FLOAT_ROUNDING_MODE_NEAR
            }
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

/// The symbols of legacy code objects, made on demand and kept: their handles must stay valid.
static CODE_SYMBOLS: Mutex<Vec<(u64, &'static Symbol)>> = Mutex::new(Vec::new());

fn code_symbols(c: hsa_code_object_t) -> Option<Vec<&'static Symbol>> {
    let elf = code_object_of(c)?;
    let mut list = CODE_SYMBOLS.lock().unwrap_or_else(|e| e.into_inner());
    if !list.iter().any(|(h, _)| *h == c.handle) {
        for s in loadable(elf).into_iter().filter(|s| s.defined) {
            let kd = s.name.ends_with(".kd").then(|| bytes_at(elf, s.value, 64)).flatten();
            let d = kd.as_deref().and_then(|k| zlocm_loader::kernel::Descriptor::parse(k).ok());
            let y = Symbol {
                exe: 0,
                kernel: d.is_some(),
                agent: hsa_agent_t { handle: 0 },
                address: 0,
                size: if d.is_some() { 64 } else { s.size as u32 },
                align: if d.is_some() { 64 } else { s.align.max(1) as u32 },
                kernarg_size: d.as_ref().map(|d| d.kernarg_size).unwrap_or(0),
                group: d.as_ref().map(|d| d.group_segment_fixed_size).unwrap_or(0),
                private: d.as_ref().map(|d| d.private_segment_fixed_size).unwrap_or(0),
                dynamic_stack: d.as_ref().is_some_and(|d| d.kernel_code_properties >> 11 & 1 != 0),
                wave: if d.as_ref().is_some_and(|d| d.wavefront_size32()) { 32 } else { 64 },
                constant: !s.writable,
                program: false,
                name: s.name,
            };
            list.push((c.handle, Box::leak(Box::new(y))));
        }
    }
    Some(list.iter().filter(|(h, _)| *h == c.handle).map(|(_, s)| *s).collect())
}

pub unsafe fn hsa_code_object_get_symbol(
    code_object: hsa_code_object_t,
    symbol_name: *const c_char,
    symbol: *mut hsa_code_symbol_t,
) -> hsa_status_t {
    // SAFETY: the caller's arguments.
    unsafe { hsa_code_object_get_symbol_from_name(code_object, std::ptr::null(), symbol_name, symbol) }
}

pub unsafe fn hsa_code_object_get_symbol_from_name(
    code_object: hsa_code_object_t,
    module_name: *const c_char,
    symbol_name: *const c_char,
    symbol: *mut hsa_code_symbol_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(symbol_name, symbol);
    let Some(syms) = code_symbols(code_object) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
    // SAFETY: C strings.
    let mut name = unsafe { CStr::from_ptr(symbol_name) }.to_string_lossy().into_owned();
    if !module_name.is_null() {
        // SAFETY: as above.
        let m = unsafe { CStr::from_ptr(module_name) }.to_string_lossy();
        if !m.is_empty() {
            name = format!("{m}::{name}");
        }
    }
    match syms.iter().find(|s| s.name == name) {
        Some(s) => {
            // SAFETY: checked not null.
            unsafe { (*symbol).handle = *s as *const Symbol as u64 };
            HSA_STATUS_SUCCESS
        }
        None => HSA_STATUS_ERROR_INVALID_SYMBOL_NAME,
    }
}

pub unsafe fn hsa_code_object_iterate_symbols(
    code_object: hsa_code_object_t,
    callback: Option<unsafe extern "C" fn(hsa_code_object_t, hsa_code_symbol_t, *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let Some(syms) = code_symbols(code_object) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
    for s in syms {
        // SAFETY: the program's callback with its data.
        let r = unsafe { cb(code_object, hsa_code_symbol_t { handle: s as *const Symbol as u64 }, data) };
        if r != HSA_STATUS_SUCCESS {
            return r;
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_code_symbol_get_info(
    code_symbol: hsa_code_symbol_t,
    attribute: hsa_code_symbol_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let s = CODE_SYMBOLS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(_, s)| *s as *const Symbol as u64 == code_symbol.handle)
        .map(|(_, s)| *s);
    let Some(s) = s else { return HSA_STATUS_ERROR_INVALID_CODE_SYMBOL };
    // SAFETY: the caller's value.
    if unsafe { symbol_info(s, attribute, value, false) } {
        HSA_STATUS_SUCCESS
    } else {
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    }
}

/// ROCr's loader's own symbol attributes (`amd_hsa_loader.hpp`).
const HSA_EXT_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT_SIZE: u32 = 100;
const HSA_EXT_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT_ALIGN: u32 = 101;

// The AMD loader extension (`hsa_ven_amd_loader_1_03_pfn_t`): C functions handed out in its table.

fn guard(f: impl FnOnce() -> hsa_status_t) -> hsa_status_t {
    if !crate::runtime::initialized() {
        return HSA_STATUS_ERROR_NOT_INITIALIZED;
    }
    zlocm_entry::call::<crate::entry::Hsa, hsa_status_t>("hsa_ven_amd_loader", f)
}

/// The executable and symbol whose kernel object or variable holds a device address.
fn symbol_at(address: u64) -> Option<&'static Symbol> {
    let list = EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    list.iter()
        // SAFETY: listed executables.
        .flat_map(|&e| unsafe { &*(e as *const Executable) }.symbols.lock().unwrap_or_else(|e| e.into_inner()).clone())
        .find(|s| {
            !s.program
                && s.address != 0
                && address.checked_sub(s.address).is_some_and(|byte| byte < u64::from(s.size.max(1)))
        })
}

fn loaded_objects() -> Vec<&'static Loaded> {
    let executables = EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    executables
        .iter()
        // SAFETY: executable handles and the loaded entries remain allocated after removal from the registry.
        .flat_map(|&exe| {
            unsafe { &*(exe as *const Executable) }.loaded.lock().unwrap_or_else(|e| e.into_inner()).clone()
        })
        .collect()
}

/// Maps an address in an allocated code image to its ELF virtual address.
fn image_at(address: u64) -> Option<(&'static Loaded, u64, usize)> {
    loaded_objects().into_iter().find_map(|loaded| {
        let layout = loaded.layout.as_ref()?;
        let origin = loaded.origin(false, &mut []).ok()?;
        let offset = address.checked_sub(origin)?;
        (layout.first <= offset && offset < layout.end).then_some((loaded, origin, offset as usize))
    })
}

pub unsafe extern "C" fn loader_query_host_address(
    device_address: *const c_void,
    host_address: *mut *const c_void,
) -> hsa_status_t {
    guard(|| {
        if device_address.is_null() || host_address.is_null() {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        let host = if let Some((loaded, origin, offset)) = image_at(device_address as u64) {
            match loaded.host_address(origin, offset) {
                Ok(host) => host,
                Err(status) => return status,
            }
        } else if symbol_at(device_address as u64).is_some_and(|symbol| symbol.kernel) {
            // AQL kernel objects are page-locked host descriptors.
            device_address
        } else {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        };
        // SAFETY: the caller supplies a writable output location.
        unsafe { host_address.write(host) };
        HSA_STATUS_SUCCESS
    })
}

pub unsafe extern "C" fn loader_query_segment_descriptors(
    segment_descriptors: *mut hsa_ven_amd_loader_segment_descriptor_t,
    num_segment_descriptors: *mut usize,
) -> hsa_status_t {
    guard(|| {
        if num_segment_descriptors.is_null() {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        // SAFETY: the caller supplies a count, zero for a count query.
        let requested = unsafe { *num_segment_descriptors };
        if (requested == 0) != segment_descriptors.is_null() {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        let objects = loaded_objects();
        let mapped =
            objects.iter().filter(|obj| obj.device.is_some()).filter_map(|obj| Some((*obj, obj.layout.as_ref()?)));
        let count = mapped.clone().count();
        if requested == 0 {
            // SAFETY: as above.
            unsafe { *num_segment_descriptors = count };
            return HSA_STATUS_SUCCESS;
        }
        if requested != count {
            return HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS;
        }
        let descriptors = mapped
            .map(|(obj, layout)| {
                let origin = obj.origin(true, &mut [])?;
                let base = origin.checked_add(layout.first).ok_or(HSA_STATUS_ERROR_INVALID_CODE_OBJECT)?;
                Ok(hsa_ven_amd_loader_segment_descriptor_t {
                    agent: obj.agent,
                    executable: hsa_executable_t { handle: obj.exe },
                    code_object_storage_type: HSA_VEN_AMD_LOADER_CODE_OBJECT_STORAGE_TYPE_MEMORY,
                    code_object_storage_base: obj.elf.as_ptr().cast(),
                    code_object_storage_size: obj.elf.len(),
                    code_object_storage_offset: layout.storage_offset,
                    segment_base: base as *const c_void,
                    segment_size: (layout.end - layout.first) as usize,
                })
            })
            .collect::<Result<Vec<_>, _>>();
        let descriptors = match descriptors {
            Ok(descriptors) => descriptors,
            Err(status) => return status,
        };
        // SAFETY: the caller supplies `requested` descriptors and we checked the count.
        unsafe { std::ptr::copy_nonoverlapping(descriptors.as_ptr(), segment_descriptors, count) };
        HSA_STATUS_SUCCESS
    })
}

pub unsafe extern "C" fn loader_query_executable(
    device_address: *const c_void,
    executable: *mut hsa_executable_t,
) -> hsa_status_t {
    guard(|| {
        if device_address.is_null() || executable.is_null() {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        let owner = image_at(device_address as u64)
            .map(|(loaded, _, _)| loaded.exe)
            .or_else(|| symbol_at(device_address as u64).map(|symbol| symbol.exe));
        let Some(owner) = owner else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
        // SAFETY: the caller supplies a writable output location.
        unsafe { executable.write(hsa_executable_t { handle: owner }) };
        HSA_STATUS_SUCCESS
    })
}

pub unsafe extern "C" fn loader_executable_iterate_loaded_code_objects(
    executable: hsa_executable_t,
    callback: Option<unsafe extern "C" fn(hsa_executable_t, hsa_loaded_code_object_t, *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    guard(|| {
        let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
        let e = exe!(executable);
        let loaded = e.loaded.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for l in loaded {
            // SAFETY: the program's callback with its data.
            let r = unsafe { cb(executable, hsa_loaded_code_object_t { handle: l as *const Loaded as u64 }, data) };
            if r != HSA_STATUS_SUCCESS {
                return r;
            }
        }
        HSA_STATUS_SUCCESS
    })
}

fn loaded_of(l: hsa_loaded_code_object_t) -> Option<&'static Loaded> {
    loaded_objects().into_iter().find(|x| *x as *const Loaded as u64 == l.handle)
}

pub unsafe extern "C" fn loader_loaded_code_object_get_info(
    loaded_code_object: hsa_loaded_code_object_t,
    attribute: hsa_ven_amd_loader_loaded_code_object_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    guard(|| {
        if value.is_null() {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        let Some(l) = loaded_of(loaded_code_object) else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
        let uri = if l.fd >= 0 {
            let path = std::fs::read_link(format!("/proc/self/fd/{}", l.fd)).unwrap_or_default();
            format!("file://{}#offset={}&size={}", path.display(), l.offset, l.elf.len())
        } else {
            format!("memory://{}#offset={:#x}&size={}", std::process::id(), l.offset, l.elf.len())
        };
        // SAFETY: `value` points at the attribute's type.
        unsafe {
            match attribute {
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_EXECUTABLE => {
                    (*value.cast::<hsa_executable_t>()).handle = l.exe
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_KIND => {
                    *value.cast::<u32>() = if l.agent.handle == 0 {
                        HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_KIND_PROGRAM
                    } else {
                        HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_KIND_AGENT
                    }
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_AGENT => {
                    if l.agent.handle == 0 {
                        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
                    }
                    *value.cast::<hsa_agent_t>() = l.agent;
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_CODE_OBJECT_STORAGE_TYPE => {
                    *value.cast::<u32>() = HSA_VEN_AMD_LOADER_CODE_OBJECT_STORAGE_TYPE_MEMORY;
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_CODE_OBJECT_STORAGE_MEMORY_BASE => {
                    *value.cast::<u64>() = l.elf.as_ptr() as u64;
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_CODE_OBJECT_STORAGE_MEMORY_SIZE => {
                    *value.cast::<u64>() = l.elf.len() as u64;
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_CODE_OBJECT_STORAGE_FILE => {
                    return HSA_STATUS_ERROR_INVALID_ARGUMENT;
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_LOAD_DELTA
                | HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_LOAD_BASE
                | HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_LOAD_SIZE => {
                    let Some(layout) = &l.layout else { return HSA_STATUS_ERROR_INVALID_CODE_OBJECT };
                    let origin = match l.origin(true, &mut []) {
                        Ok(origin) => origin,
                        Err(status) => return status,
                    };
                    match attribute {
                        HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_LOAD_DELTA => *value.cast::<i64>() = origin as i64,
                        HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_LOAD_BASE => {
                            *value.cast::<u64>() = origin + layout.first
                        }
                        _ => *value.cast::<u64>() = layout.end - layout.first,
                    }
                }
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_URI_LENGTH => *value.cast::<u32>() = uri.len() as u32,
                HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_URI => {
                    std::ptr::copy_nonoverlapping(uri.as_ptr(), value.cast::<u8>(), uri.len())
                }
                _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
            }
        }
        HSA_STATUS_SUCCESS
    })
}

pub unsafe extern "C" fn loader_code_object_reader_create_from_file_with_offset_size(
    file: hsa_file_t,
    offset: usize,
    size: usize,
    code_object_reader: *mut hsa_code_object_reader_t,
) -> hsa_status_t {
    guard(|| {
        if code_object_reader.is_null() || size == 0 {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        match read_file(file, offset, size) {
            Some(elf) => new_reader(elf, file, offset, code_object_reader),
            None => HSA_STATUS_ERROR_INVALID_FILE,
        }
    })
}

pub unsafe extern "C" fn loader_iterate_executables(
    callback: Option<unsafe extern "C" fn(hsa_executable_t, *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    guard(|| {
        let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
        let list = EXECUTABLES.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for e in list {
            // SAFETY: the program's callback with its data.
            let r = unsafe { cb(hsa_executable_t { handle: e as u64 }, data) };
            if r != HSA_STATUS_SUCCESS {
                return r;
            }
        }
        HSA_STATUS_SUCCESS
    })
}
