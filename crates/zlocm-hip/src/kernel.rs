//! Kernels: from a host stub or a module function to the AMD GPU kernel (of the architecture `ZLOCM_ARCH` picks),
//! its PTX translation loaded into the CUDA context, and its launch. A program is one code object's kernels;
//! translations are made on first launch and kept per program, kernel and device, until the program is dropped
//! (its module unloaded, its fat binary unregistered). `ZLOCM_DUMP=DIR` writes each code object a launch needed to
//! `DIR/<hash>.co`, and the PTX of each kernel translated to `DIR/<hash>-<name prefix>-<name hash>.ptx`.

use crate::extra::REGISTRY;
use crate::imp::ctx;
use std::collections::{HashMap, HashSet};
use std::ffi::{CString, c_char, c_int, c_void};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, Weak};
use zlocm_cuda::{CUfunction, CUmodule, CUstream, Driver};
use zlocm_hip_sys::*;
use zlocm_loader::kernel::{Arg, Kernel};

/// `__CudaFatBinaryWrapper`, which hipcc emits for each binary and passes to `__hipRegisterFatBinary`.
#[repr(C)]
struct FatBinaryWrapper {
    magic: u32,
    version: u32,
    binary: *const u8,
    _dummy: *const c_void,
}

/// "HIPF".
const WRAPPER_MAGIC: u32 = 0x4849_5046;

/// The kernels of one code object, for the reported architecture, its copies in device memory and its kernels
/// loaded so far. Dropping it frees what no launch holds any more; fields drop in order, so the copies are freed
/// first, and cuMemFree waits for the device's work: launches made have finished when the modules are unloaded.
pub struct Program {
    pub kernels: HashMap<String, Arc<Kernel>>,
    /// Hash of the code object.
    hash: u64,
    image: zlocm_loader::kernel::Image,
    /// The image on each device it was needed on.
    copies: Mutex<HashMap<c_int, DeviceImage>>,
    /// Kernels translated and loaded, by name and device.
    loaded: Mutex<HashMap<(String, c_int), Arc<Loaded>>>,
    /// The modules handle of the fat binary it is the program of, whose managed variables it points at.
    fat_binary: std::sync::OnceLock<usize>,
    /// For a program made of another's image and code of zlocm's own (`with_code`): that program, whose image in
    /// device memory it runs on.
    parent: Option<Weak<Program>>,
    /// The programs made of this one's image and code of zlocm's own, by that code's hash and the function it calls.
    derived: Mutex<HashMap<(u64, u64), Arc<Program>>>,
}

/// A code object's image in one device's memory: its segments copied, relocations applied. Freed on drop.
struct DeviceImage {
    device: c_int,
    base: u64,
}

impl Drop for DeviceImage {
    fn drop(&mut self) {
        // SAFETY: allocated on `device` by `Program::device_image`, freed with its program. cuMemFree waits
        // for the device's work, launches already made included.
        ctx::on_device(self.device, |d| unsafe {
            (d.cuMemFree_v2)(self.base);
        });
    }
}

/// A CUDA module loaded on one device, unloaded on drop.
struct Module {
    module: CUmodule,
    device: c_int,
}

// SAFETY: a CUDA module handle may be used from any thread.
unsafe impl Send for Module {}
unsafe impl Sync for Module {}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: loaded on `device` and unloaded once, here; the functions taken from it go with their owner.
        ctx::on_device(self.device, |d| unsafe {
            (d.cuModuleUnload)(self.module);
        });
    }
}

/// A kernel translated and loaded on one device.
/// Its program holds it, and the program's image it runs on; the LDS pools are a field before the module, freed
/// (waiting for the device) before it is unloaded.
pub struct Loaded {
    /// The translation with LDS in global memory, made at the first launch needing more LDS than a block can have.
    global: Mutex<Option<Arc<GlobalLds>>>,
    /// The address of the program's code object in device memory: the entry's `codebase` parameter.
    code_base: u64,
    func: CUfunction,
    /// The module of `func`, loaded while the kernel is.
    _module: Arc<Module>,
    kernel: Arc<Kernel>,
    kernarg_bytes: u32,
    group_segment_bytes: u32,
    threads_per_wave: u32,
    wave_size: u32,
    /// Whether it has a dynamic stack and recurses (`stack::reserve`).
    recursive: bool,
    /// The program, for the translation with LDS in global memory.
    program: Weak<Program>,
}

/// A kernel translated with its LDS in global memory (`zlocm_ptx::Module::global_lds`), and the pools of LDS slots
/// (`zlocm_ptx::LDS_POOL_FLAGS`) its launches take: (device address, slots, bytes per slot), the last the
/// largest. Earlier pools are kept, as launches still running may use them; all are freed on drop.
struct GlobalLds {
    func: CUfunction,
    module: Arc<Module>,
    pools: Mutex<Vec<(u64, u32, u32)>>,
}

// SAFETY: CUDA function handles may be used from any thread.
unsafe impl Send for Loaded {}
unsafe impl Sync for Loaded {}
// SAFETY: as for `Loaded`.
unsafe impl Send for GlobalLds {}
unsafe impl Sync for GlobalLds {}

impl Drop for GlobalLds {
    fn drop(&mut self) {
        let pools = std::mem::take(self.pools.get_mut().unwrap());
        // SAFETY: allocated on the module's device by `pool`; cuMemFree waits for the launches using them.
        ctx::on_device(self.module.device, |d| {
            for (at, _, _) in pools {
                unsafe { (d.cuMemFree_v2)(at) };
            }
        });
    }
}

/// The program of each registered fat binary, by its modules handle.
static FAT_BINARY_PROGRAMS: Mutex<Option<HashMap<usize, Arc<Program>>>> = Mutex::new(None);

/// Programs loaded as modules (`hipModule_t`, `hipLibrary_t`), by handle, until unloaded.
static MODULES: Mutex<Option<HashMap<usize, Arc<Program>>>> = Mutex::new(None);

/// Copies `bytes` to device address `at` on a stream of its own that does not synchronize with the legacy stream,
/// which may be capturing; the copy has finished on return.
pub(crate) fn copy_apart(d: &Driver, at: u64, bytes: &[u8]) -> Result<(), hipError_t> {
    let mut stream = std::ptr::null_mut();
    // SAFETY: `at` holds `bytes.len()` bytes; the copy has finished when the stream is synchronized.
    ctx::check(unsafe {
        match (d.cuStreamCreate)(&mut stream, 1) {
            0 => {
                let r = match (d.cuMemcpyAsync)(at, bytes.as_ptr() as u64, bytes.len(), stream) {
                    0 => (d.cuStreamSynchronize)(stream),
                    r => r,
                };
                (d.cuStreamDestroy_v2)(stream);
                r
            }
            r => r,
        }
    })
}

impl Program {
    /// The kernels of the code object for the reported architecture among those in `image` (a code object,
    /// offload bundle or host binary).
    pub fn new(image: &[u8]) -> Result<Program, hipError_t> {
        let mach = ctx::profile().elf_mach;
        let invalid = |what: &str, e: &dyn std::fmt::Display| {
            eprintln!("zlocm: invalid code object ({what}): {e}");
            hipErrorInvalidImage
        };
        let co = zlocm_loader::extract_for(image, mach)
            .map_err(|e| invalid("container", &e))?
            .into_iter()
            .next()
            .ok_or(hipErrorNoBinaryForGpu)?;
        let mut h = DefaultHasher::new();
        co.data.hash(&mut h);
        let hash = h.finish();
        dump(&format!("{hash:016x}.co"), &co.data);
        let kernels = zlocm_loader::kernel::kernels(&co.data)
            .map_err(|e| invalid("kernels", &e))?
            .into_iter()
            .map(|k| (k.name.clone(), Arc::new(k)))
            .collect();
        let image = zlocm_loader::kernel::image(&co.data).map_err(|e| invalid("segments", &e))?;
        Ok(Program {
            kernels,
            hash,
            image,
            copies: Mutex::default(),
            loaded: Mutex::default(),
            fat_binary: Default::default(),
            parent: None,
            derived: Mutex::default(),
        })
    }

    /// The program whose image on the current device holds the device address `at`, and the offset of `at` in its
    /// image: among the fat binaries' and the modules' programs.
    pub fn containing(at: u64) -> Option<(Arc<Program>, u64)> {
        let device = ctx::current();
        let fat = FAT_BINARY_PROGRAMS.lock().unwrap().as_ref().map(|m| m.values().cloned().collect::<Vec<_>>());
        let modules = MODULES.lock().unwrap().as_ref().map(|m| m.values().cloned().collect::<Vec<_>>());
        fat.into_iter().chain(modules).flatten().find_map(|p| {
            let base = p.copies.lock().unwrap().get(&device)?.base;
            (base <= at && at < base + p.image.size).then(|| (p.clone(), at - base))
        })
    }

    /// Whether a function symbol of the image starts at `offset`.
    pub fn has_function(&self, offset: u64) -> bool {
        self.image.functions.contains(&offset)
    }

    /// This program's image with the kernels of the code object `code` (one of zlocm's own, which reads no memory
    /// of its own) placed past it, to be translated as one program: their calls through a pointer may go to the
    /// function at `target` in this image, as to any whose address the image holds. It runs on this program's image
    /// in device memory.
    pub fn with_code(self: &Arc<Self>, code: &[u8], target: u64) -> Result<Arc<Program>, hipError_t> {
        let mut h = DefaultHasher::new();
        code.hash(&mut h);
        let key = (h.finish(), target);
        if let Some(p) = self.derived.lock().unwrap().get(&key) {
            return Ok(p.clone());
        }
        let own = Program::new(code)?;
        let shift = self.image.size.next_multiple_of(0x1_0000);
        let mut image = self.image.clone();
        image.segments.extend(own.image.segments.iter().map(|(a, d)| (a + shift, d.clone())));
        image.functions.extend(own.image.functions.iter().map(|f| f + shift));
        // Not loaded (the program's own image is): the relocation only names the target as a function whose address
        // the code may hold.
        image.relative.push((u64::MAX, target as i64));
        image.size = shift + own.image.size;
        let kernels = own
            .kernels
            .iter()
            .map(|(name, k)| {
                let mut k = Kernel::clone(k);
                k.entry += shift;
                (name.clone(), Arc::new(k))
            })
            .collect();
        let mut h = DefaultHasher::new();
        (self.hash, key).hash(&mut h);
        let p = Arc::new(Program {
            kernels,
            hash: h.finish(),
            image,
            copies: Mutex::default(),
            loaded: Mutex::default(),
            fat_binary: Default::default(),
            parent: Some(Arc::downgrade(self)),
            derived: Mutex::default(),
        });
        Ok(self.derived.lock().unwrap().entry(key).or_insert(p).clone())
    }

    /// Registers a program loaded as a module; its handle is the program's address.
    pub fn into_module(self) -> *mut c_void {
        let p = Arc::new(self);
        let handle = Arc::as_ptr(&p) as usize;
        MODULES.lock().unwrap().get_or_insert_with(HashMap::new).insert(handle, p);
        handle as *mut c_void
    }

    /// The program of a module handle; `hipErrorInvalidResourceHandle` for null or one not loaded, as CUDA's
    /// module functions answer `CUDA_ERROR_INVALID_HANDLE`.
    pub fn of_module(module: *const c_void) -> Result<Arc<Program>, hipError_t> {
        let all = MODULES.lock().unwrap();
        all.as_ref().and_then(|m| m.get(&(module as usize))).cloned().ok_or(hipErrorInvalidResourceHandle)
    }

    /// Unloads a module: its program is dropped once no function or launch holds it.
    pub fn unload(module: *const c_void) -> Result<(), hipError_t> {
        let p = MODULES.lock().unwrap().as_mut().and_then(|m| m.remove(&(module as usize)));
        p.map(drop).ok_or(hipErrorInvalidResourceHandle)
    }

    /// The address of the image on the current device, copied there on first use. Kernels read constant data through it; global
    /// variables live in it.
    fn device_image(&self) -> Result<u64, hipError_t> {
        if let Some(parent) = &self.parent {
            return parent.upgrade().ok_or(hipErrorInvalidResourceHandle)?.device_image();
        }
        let d = ctx::bind()?;
        let device = ctx::current();
        let mut copies = self.copies.lock().unwrap();
        if let Some(c) = copies.get(&device) {
            return Ok(c.base);
        }
        if !self.image.unsupported_relocations.is_empty() {
            eprintln!(
                "zlocm: code object {:016x}: relocation types {:?} not applied",
                self.hash, self.image.unsupported_relocations
            );
        }
        let mut bytes = vec![0u8; self.image.size.max(1) as usize];
        for (addr, data) in &self.image.segments {
            bytes[*addr as usize..*addr as usize + data.len()].copy_from_slice(data);
        }
        let _relaxed = ctx::RelaxedCapture::new(d);
        let mut base = 0;
        // SAFETY: plain allocation of the image's size.
        ctx::check(unsafe { (d.cuMemAlloc_v2)(&mut base, bytes.len()) })?;
        // Freed on drop, should the copy fail.
        let copy = DeviceImage { device, base };
        for &(off, addend) in &self.image.relative {
            let v = base.wrapping_add(addend as u64);
            if let Some(w) = bytes.get_mut(off as usize..off as usize + 8) {
                w.copy_from_slice(&v.to_le_bytes());
            }
        }
        // The device pointers of managed variables, to their memory.
        for (name, at) in self.fat_binary.get().map_or(Ok(Vec::new()), |&m| crate::managed::bind(d, m))? {
            if let Some(&(_, off, 8)) = self.image.symbols.iter().find(|(n, _, _)| *n == name)
                && let Some(w) = bytes.get_mut(off as usize..off as usize + 8)
            {
                w.copy_from_slice(&at.to_le_bytes());
            }
        }
        copy_apart(d, base, &bytes)?;
        copies.insert(device, copy);
        Ok(base)
    }

    /// Device address and size of the global variable `name` on the current device.
    pub fn global(&self, name: &str) -> Result<(u64, usize), hipError_t> {
        let &(_, addr, size) = self.image.symbols.iter().find(|(n, _, _)| n == name).ok_or(hipErrorNotFound)?;
        Ok((self.device_image()? + addr, size as usize))
    }

    /// The program of the fat binary registered as `modules` (the handle `__hipRegisterFatBinary` returned).
    pub fn of_fat_binary(modules: usize) -> Result<Arc<Program>, hipError_t> {
        if let Some(p) = FAT_BINARY_PROGRAMS.lock().unwrap().get_or_insert_with(HashMap::new).get(&modules) {
            return Ok(p.clone());
        }
        // SAFETY: `modules` came from __hipRegisterFatBinary, which boxed the wrapper pointer hipcc passed; the
        // wrapper and its bundle live as long as the binary, which is loaded while its kernels can be launched.
        let wrapper = unsafe { &*(*(modules as *const *const c_void) as *const FatBinaryWrapper) };
        if wrapper.magic != WRAPPER_MAGIC {
            return Err(hipErrorInvalidImage);
        }
        let image = unsafe { image_at(wrapper.binary) }?;
        let p = Program::new(image)?;
        p.fat_binary.set(modules).expect("a new program");
        let p = Arc::new(p);
        // A thread that got here first keeps its program, which addresses may already point into.
        let mut all = FAT_BINARY_PROGRAMS.lock().unwrap();
        Ok(all.get_or_insert_with(HashMap::new).entry(modules).or_insert(p).clone())
    }

    /// Forgets the program of the fat binary registered as `modules`, which is being unregistered (its handle may
    /// be reused for another). Its device memory and modules are kept: unregistering runs at exit, when other
    /// threads may still launch its kernels and freeing would wait for the device.
    pub fn forget(modules: usize) {
        let p = FAT_BINARY_PROGRAMS.lock().unwrap().as_mut().and_then(|c| c.remove(&modules));
        std::mem::forget(p);
    }

    /// Translates and loads kernel `name` on the current device, once.
    pub fn load(self: &Arc<Self>, name: &str) -> Result<Arc<Loaded>, hipError_t> {
        let d = ctx::bind()?;
        let kernel = self.kernels.get(name).ok_or(hipErrorNotFound)?.clone();
        // A kernel with a dynamic stack is made for the device's stack size limit at its launch.
        let stack = crate::stack::of(&kernel);
        let key = (stack.map_or_else(|| name.to_string(), |s| format!("{name}\0{s}")), ctx::current());
        if let Some(l) = self.loaded.lock().unwrap().get(&key).cloned() {
            if l.recursive {
                crate::stack::reserve(d, stack.unwrap_or(0))?;
            }
            return Ok(l);
        }
        let code_base = self.device_image()?;
        // A kernel whose own LDS is more than a block can have is only made with LDS in global memory.
        let global = kernel.group_segment_fixed_size.max(kernel.descriptor.group_segment_fixed_size) > block_shared()?;
        let made = stack.map(|s| crate::stack::sized(&kernel, s));
        let (module, func, m) = self.function(d, made.as_deref().unwrap_or(&kernel), global)?;
        let module = Arc::new(module);
        let made = global.then(|| Arc::new(GlobalLds { func, module: module.clone(), pools: Mutex::default() }));
        let l = Arc::new(Loaded {
            func,
            _module: module,
            kernel,
            kernarg_bytes: m.kernarg_bytes,
            group_segment_bytes: m.group_segment_bytes,
            threads_per_wave: m.threads_per_wave,
            wave_size: m.wave_size,
            recursive: stack.is_some() && crate::stack::recursive(&m),
            code_base,
            program: Arc::downgrade(self),
            global: Mutex::new(made),
        });
        // A kernel another thread loaded meanwhile is kept; this one is unloaded after the lock is released.
        let kept = self.loaded.lock().unwrap().entry(key).or_insert_with(|| l.clone()).clone();
        drop(l);
        if kept.recursive {
            crate::stack::reserve(d, stack.unwrap_or(0))?;
        }
        Ok(kept)
    }

    /// `kernel` translated (with its LDS in global memory when `global_lds`), compiled (or taken from the cache)
    /// and loaded on the current device: its module, entry and translation.
    fn function(
        &self,
        d: &'static Driver,
        kernel: &Kernel,
        global_lds: bool,
    ) -> Result<(Module, CUfunction, zlocm_ptx::Module), hipError_t> {
        let _relaxed = ctx::RelaxedCapture::new(d);
        let sm = sm()?;
        let started = std::time::Instant::now();
        let m = self.translate(kernel, global_lds, sm)?;
        let module = Module { module: cubin_module(d, &kernel.name, &m, sm, started)?, device: ctx::current() };
        let mut func = std::ptr::null_mut();
        let entry = CString::new(zlocm_ptx::ENTRY).unwrap();
        // SAFETY: `module` was just loaded; the entry name is NUL-terminated.
        ctx::check(unsafe { (d.cuModuleGetFunction)(&mut func, module.module, entry.as_ptr()) })?;
        Ok((module, func, m))
    }

    /// The PTX translation of `kernel` for `sm`, dumped with `ZLOCM_DUMP`.
    fn translate(&self, kernel: &Kernel, global_lds: bool, sm: u32) -> Result<zlocm_ptx::Module, hipError_t> {
        let name = &kernel.name;
        let translate = if global_lds { zlocm_ptx::translate_global_lds } else { zlocm_ptx::translate };
        let m = translate(kernel, &self.image, ctx::profile(), sm)
            .map_err(|e| crate::entry::unimplemented::<hipError_t>(&format!("kernel {name}: {e}")))?;
        let suffix = if global_lds { "-global-lds" } else { "" };
        dump(&format!("{:016x}-{}{suffix}.ptx", self.hash, short(name)), format!("// {name}\n{}", m.ptx).as_bytes());
        Ok(m)
    }
}

/// The translation `m` of kernel `name` loaded as a CUDA module: its cubin from the cache, or compiled (whole, or
/// in parts by nvPTXCompiler) and cached. Compiles of 10 s or more are reported.
fn cubin_module(
    d: &Driver,
    name: &str,
    m: &zlocm_ptx::Module,
    sm: u32,
    started: std::time::Instant,
) -> Result<CUmodule, hipError_t> {
    let entry = match m.ptx.is_empty() {
        true => crate::cache::parts_key(&m.parts, sm, driver_version(d)),
        false => crate::cache::key(&m.ptx, sm, driver_version(d)),
    };
    if let Some(module) = crate::cache::load(&entry).and_then(|cubin| load_image(d, &cubin).ok()) {
        return Ok(module);
    }
    let translated = started.elapsed();
    let cubin = match crate::ptxc::get().filter(|_| !m.parts.is_empty()) {
        Some(c) => compile_parts(d, c, name, &m.parts, sm)?,
        None if m.ptx.is_empty() => {
            let why = "too large to compile whole; ZLOCM_PTXCOMPILER compiles it in parts";
            return Err(crate::entry::unimplemented::<hipError_t>(&format!("kernel {name}: {why}")));
        }
        None => compile(d, name, m.ptx.clone())?,
    };
    crate::cache::store(&entry, &cubin);
    let compiled = started.elapsed() - translated;
    if compiled.as_secs() >= 10 {
        // Minutes of ptxas look like a hang otherwise.
        let lines: usize = match m.ptx.is_empty() {
            true => m.parts.iter().map(|p| p.lines().count()).sum(),
            false => m.ptx.lines().count(),
        };
        eprintln!(
            "zlocm: kernel {name}: translated in {:.1} s, {lines} PTX lines compiled by CUDA in {:.1} s (cached)",
            translated.as_secs_f64(),
            compiled.as_secs_f64()
        );
    }
    load_image(d, &cubin)
}

/// The program and kernel name registered for `host_stub`.
pub fn find(host_stub: *const c_void) -> Result<(Arc<Program>, String), hipError_t> {
    // The registry stays locked until the program is found: its fat binary is not unregistered meanwhile.
    let r = REGISTRY.lock().unwrap();
    let (m, _, n) =
        r.functions.iter().find(|(_, h, _)| *h == host_stub as usize).ok_or(hipErrorInvalidDeviceFunction)?;
    Ok((Program::of_fat_binary(*m)?, n.clone()))
}

/// The kernel `f` names: a function handle (`hipFunction_t`, `hipKernel_t`), or a host stub registered by
/// `__hipRegisterFunction`, as HIP takes either where a kernel's address is asked for.
pub fn kernel_of(f: *const c_void) -> Result<(Arc<Program>, String), hipError_t> {
    match Function::of_handle(f) {
        Some(func) => Ok((func.program()?, func.name.clone())),
        None => find(f),
    }
}

/// The kernel `f` names (`kernel_of`), loaded on the current device.
pub fn loaded(f: *const c_void) -> Result<Arc<Loaded>, hipError_t> {
    let (program, name) = kernel_of(f)?;
    program.load(&name)
}

/// Device address and size of the variable whose host shadow is `symbol`.
pub fn symbol(symbol: *const c_void) -> Result<(u64, usize), hipError_t> {
    // The registry stays locked until the program is found: its fat binary is not unregistered meanwhile.
    let program = {
        let r = REGISTRY.lock().unwrap();
        let (m, _, n) = r.vars.iter().find(|(_, h, _)| *h == symbol as usize).ok_or(hipErrorInvalidSymbol)?;
        (Program::of_fat_binary(*m)?, n.clone())
    };
    program.0.global(&program.1)
}

/// The device address `offset` bytes into the variable whose host shadow is `symbol`, with `bytes` of it there.
pub fn symbol_range(symbol: *const c_void, offset: usize, bytes: usize) -> Result<*mut c_void, hipError_t> {
    let (addr, size) = self::symbol(symbol)?;
    if offset.checked_add(bytes).is_none_or(|end| end > size) {
        return Err(hipErrorInvalidValue);
    }
    Ok((addr + offset as u64) as usize as *mut c_void)
}

/// The bytes of the code object, offload bundle or compressed bundle at `p`, whose size is in its own headers.
///
/// # Safety
/// `p` must point to such an image, valid for the program's lifetime.
pub unsafe fn image_at(p: *const u8) -> Result<&'static [u8], hipError_t> {
    let peek = |at: usize, len: usize| unsafe { std::slice::from_raw_parts(p.add(at), len) }.to_vec();
    let head = peek(0, 64);
    let len = if head.starts_with(b"\x7fELF") {
        // Section headers end the file; program-header segments may reach further.
        let u64_at = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
        let u16_at = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
        let (phoff, shoff) = (u64_at(&head, 32), u64_at(&head, 40));
        let (phentsize, phnum, shentsize, shnum) =
            (u16_at(&head, 54), u16_at(&head, 56), u16_at(&head, 58), u16_at(&head, 60));
        let mut end = shoff + shentsize * shnum;
        for i in 0..phnum {
            let ph = peek(phoff + i * phentsize, phentsize);
            end = end.max(u64_at(&ph, 8) + u64_at(&ph, 32));
        }
        end
    } else {
        zlocm_loader::bundle::length(peek).map_err(|_| hipErrorInvalidImage)?
    };
    Ok(unsafe { std::slice::from_raw_parts(p, len) })
}

/// `HIP_LAUNCH_PARAM_*` keys of `hipModuleLaunchKernel`'s `extra`.
const LAUNCH_PARAM_BUFFER_POINTER: usize = 1;
const LAUNCH_PARAM_BUFFER_SIZE: usize = 2;
const LAUNCH_PARAM_END: usize = 3;

/// The kernel's arguments: either `args[i]` points at explicit argument `i`, or `extra` holds one buffer with
/// all of them laid out.
pub enum Args {
    Pointers(*mut *mut c_void),
    Extra(*mut *mut c_void),
}

impl Args {
    /// The arguments of a launch given both ways: the pointers when there are any, else `extra`.
    pub fn new(params: *mut *mut c_void, extra: *mut *mut c_void) -> Args {
        if params.is_null() && !extra.is_null() { Args::Extra(extra) } else { Args::Pointers(params) }
    }

    /// Writes the explicit arguments of `k` into `kernarg`.
    fn write(&self, k: &Kernel, kernarg: &mut [u8]) -> Result<(), hipError_t> {
        match *self {
            Args::Pointers(p) => {
                if p.is_null() && k.args.iter().any(|a| !a.hidden()) {
                    return Err(hipErrorInvalidValue);
                }
                for (i, a) in k.args.iter().filter(|a| !a.hidden()).enumerate() {
                    // SAFETY: HIP's contract: `args[i]` points at explicit argument `i`, of the kernel's size for it.
                    let src = unsafe { *p.add(i) } as *const u8;
                    let dst = &mut kernarg[a.offset as usize..(a.offset + a.size) as usize];
                    dst.copy_from_slice(unsafe { std::slice::from_raw_parts(src, a.size as usize) });
                }
            }
            Args::Extra(e) => {
                let (mut buf, mut size) = (std::ptr::null::<u8>(), 0usize);
                let mut i = 0;
                loop {
                    // SAFETY: `extra` is a key/value list ending with HIP_LAUNCH_PARAM_END.
                    let key = unsafe { *e.add(i) } as usize;
                    match key {
                        LAUNCH_PARAM_BUFFER_POINTER => buf = unsafe { *e.add(i + 1) } as *const u8,
                        // SAFETY: the value points at the buffer's size.
                        LAUNCH_PARAM_BUFFER_SIZE => size = unsafe { *(*e.add(i + 1) as *const usize) },
                        LAUNCH_PARAM_END => break,
                        _ => return Err(hipErrorInvalidValue),
                    }
                    i += 2;
                }
                let explicit =
                    k.args.iter().filter(|a| a.hidden()).map(|a| a.offset as usize).min().unwrap_or(kernarg.len());
                let n = size.min(explicit);
                if !buf.is_null() {
                    kernarg[..n].copy_from_slice(unsafe { std::slice::from_raw_parts(buf, n) });
                }
            }
        }
        Ok(())
    }
}

/// A `dim3`.
pub fn dim(x: u32, y: u32, z: u32) -> dim3 {
    dim3 { x, y, z }
}

/// A launch of a translated kernel, ready for CUDA: the entry's three parameters (kernarg bytes, dispatch packet,
/// code base) and its CUDA dimensions.
pub struct Prepared {
    loaded: Arc<Loaded>,
    /// The kernel's program, which holds the image `code_base` points into, held until the launch is made.
    program: Arc<Program>,
    pub func: CUfunction,
    pub grid: dim3,
    /// Threads of the CUDA block: whole waves of the workgroup.
    pub threads: u32,
    pub lds: u32,
    kernarg: Vec<u8>,
    packet: [u8; zlocm_ptx::PACKET_BYTES],
    code_base: u64,
    /// The LDS pool, for a translation with LDS in global memory (its fourth parameter); else unused.
    lds_pool: u64,
}

impl Prepared {
    /// Keeps the kernel loaded for the rest of the process: a CUDA graph holds its function (a node, a launch
    /// captured), and graphs copy nodes into clones and instances whose lifetimes zlocm does not follow.
    pub fn pin(&self) {
        /// A kernel pinned, with its program, which holds the image it runs on.
        type Pinned = (Arc<Loaded>, Arc<Program>);
        static PINNED: Mutex<Vec<Pinned>> = Mutex::new(Vec::new());
        let mut pinned = PINNED.lock().unwrap();
        if !pinned.iter().any(|(l, _)| Arc::ptr_eq(l, &self.loaded)) {
            pinned.push((self.loaded.clone(), self.program.clone()));
        }
    }

    /// The kernel parameters, pointing into `self`; CUDA copies what they point at when it takes them, and reads
    /// as many as the entry has (three, or four with LDS in global memory).
    pub fn params(&mut self) -> [*mut c_void; 4] {
        [
            self.kernarg.as_mut_ptr() as *mut c_void,
            self.packet.as_mut_ptr() as *mut c_void,
            &mut self.code_base as *mut u64 as *mut c_void,
            &mut self.lds_pool as *mut u64 as *mut c_void,
        ]
    }

    /// Launches it on `stream`, as a cooperative launch when `cooperative`.
    pub fn launch(&mut self, stream: CUstream, cooperative: bool) -> hipError_t {
        let d = match ctx::bind() {
            Ok(d) => d,
            Err(e) => return e,
        };
        let mut capturing = 0;
        // SAFETY: a stream of the current context, or a null or special one, which CUDA answers for.
        if unsafe { (d.cuStreamIsCapturing)(stream, &mut capturing) } == 0 && capturing != 0 {
            self.pin();
        }
        let (func, g, threads, lds) = (self.func, self.grid, self.threads, self.lds);
        let mut params = self.params();
        let p = params.as_mut_ptr();
        // SAFETY: the parameters match the entry's; CUDA copies them at launch.
        let r = unsafe {
            if cooperative {
                (d.cuLaunchCooperativeKernel)(func, g.x, g.y, g.z, threads, 1, 1, lds, stream, p)
            } else {
                (d.cuLaunchKernel)(func, g.x, g.y, g.z, threads, 1, 1, lds, stream, p, std::ptr::null_mut())
            }
        };
        ctx::hip(r)
    }
}

/// Launches `l` with a grid of `grid` workgroups of `block` work-items.
pub fn launch(l: &Arc<Loaded>, grid: dim3, block: dim3, shared: u32, stream: CUstream, args: Args) -> hipError_t {
    match prepare(l, grid, block, shared, args, 0) {
        Ok(mut p) => p.launch(stream, false),
        Err(e) => e,
    }
}

/// Whether the kernel takes `hidden_multigrid_sync_arg`, which grid-wide synchronization reads.
pub fn wants_grid_sync(l: &Loaded) -> bool {
    l.kernel.args.iter().any(|a| a.kind == "hidden_multigrid_sync_arg")
}

/// The most work-items a workgroup of `k` can have: its own bound (`amdgpu-flat-work-group-size`, 0 when it has
/// none) within the device's 1024.
pub fn max_threads(k: &Kernel) -> u32 {
    match k.max_flat_workgroup_size {
        0 => 1024,
        n => n.min(1024),
    }
}

/// The CUDA launch of `l`; `grid_sync` is the device address `hidden_multigrid_sync_arg` gets.
pub fn prepare(
    l: &Arc<Loaded>,
    grid: dim3,
    block: dim3,
    shared: u32,
    args: Args,
    grid_sync: u64,
) -> Result<Prepared, hipError_t> {
    let d = ctx::bind()?;
    // A module unloaded meanwhile is a handle no longer valid, not a launch on freed memory.
    let program = l.program.upgrade().ok_or(hipErrorInvalidResourceHandle)?;
    let k = &l.kernel;
    if crate::entry::tracing() {
        eprintln!(
            "zlocm: launch {} grid {}x{}x{} block {}x{}x{} lds {shared}",
            k.name, grid.x, grid.y, grid.z, block.x, block.y, block.z
        );
    }
    let threads = block.x as u64 * block.y as u64 * block.z as u64;
    // The grid in work-items, which the dispatch packet holds in 32 bits.
    let items = [grid.x as u64 * block.x as u64, grid.y as u64 * block.y as u64, grid.z as u64 * block.z as u64];
    if threads == 0
        || threads > max_threads(k) as u64
        || items.contains(&0)
        || items.iter().any(|&n| n > u32::MAX as u64)
    {
        return Err(hipErrorInvalidConfiguration);
    }
    let mut kernarg = vec![0u8; l.kernarg_bytes as usize];
    args.write(k, &mut kernarg)?;
    write_hidden(k, &mut kernarg, grid, block, shared, grid_sync);
    let lds = l.group_segment_bytes + shared;
    // As AMD's runtime: no more LDS than the architecture's.
    if lds > ctx::profile().lds_per_workgroup {
        return Err(hipErrorInvalidValue);
    }
    let cuda_threads = l.cuda_threads(threads as u32);
    let (func, shared, global) = l.entry(d, lds)?;
    let lds_pool = match global {
        Some(g) => g.pool(lds, cuda_threads)?,
        None => 0,
    };
    let packet = packet(block, items, lds);
    let code_base = l.code_base;
    Ok(Prepared {
        loaded: l.clone(),
        program,
        func,
        grid,
        threads: cuda_threads,
        lds: shared,
        kernarg,
        packet,
        code_base,
        lds_pool,
    })
}

/// Writes the hidden arguments of `k` a launch of `grid` workgroups of `block` work-items sets.
fn write_hidden(k: &Kernel, kernarg: &mut [u8], grid: dim3, block: dim3, shared: u32, grid_sync: u64) {
    let dims = if grid.z > 1 || block.z > 1 {
        3
    } else if grid.y > 1 || block.y > 1 {
        2
    } else {
        1
    };
    let put = |b: &mut [u8], a: &Arg, v: u64| {
        let n = a.size.min(8) as usize;
        b[a.offset as usize..a.offset as usize + n].copy_from_slice(&v.to_le_bytes()[..n]);
    };
    for a in k.args.iter().filter(|a| a.hidden()) {
        let v = match a.kind.as_str() {
            "hidden_block_count_x" => grid.x as u64,
            "hidden_block_count_y" => grid.y as u64,
            "hidden_block_count_z" => grid.z as u64,
            "hidden_group_size_x" => block.x as u64,
            "hidden_group_size_y" => block.y as u64,
            "hidden_group_size_z" => block.z as u64,
            "hidden_grid_dims" => dims,
            "hidden_dynamic_lds_size" => shared as u64,
            "hidden_multigrid_sync_arg" => grid_sync,
            _ => 0,
        };
        put(kernarg, a, v);
    }
}

/// The HSA kernel dispatch packet of a launch: workgroup size, grid size in work-items, group segment size.
fn packet(block: dim3, items: [u64; 3], lds: u32) -> [u8; zlocm_ptx::PACKET_BYTES] {
    let mut packet = [0u8; zlocm_ptx::PACKET_BYTES];
    for (o, v) in [(4, block.x), (6, block.y), (8, block.z)] {
        packet[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
    }
    for (o, v) in [(12, items[0] as u32), (16, items[1] as u32), (20, items[2] as u32), (28, lds)] {
        packet[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    packet
}

impl GlobalLds {
    /// A pool with a slot of `lds` bytes for each workgroup of `threads` CUDA threads that can be resident on the
    /// device at once: the last made, or a new one.
    fn pool(&self, lds: u32, threads: u32) -> Result<u64, hipError_t> {
        let d = ctx::bind()?;
        let mut per_sm = 0;
        let shared = zlocm_ptx::LDS_SHARED_BYTES as usize;
        // SAFETY: a plain query of a loaded function.
        ctx::check(unsafe {
            (d.cuOccupancyMaxActiveBlocksPerMultiprocessor)(&mut per_sm, self.func, threads as c_int, shared)
        })?;
        let sms = ctx::attribute(ctx::current(), zlocm_cuda::attr::MULTIPROCESSOR_COUNT)?;
        let slots = (per_sm.max(1) * sms.max(1)) as u32;
        let stride = lds.next_multiple_of(256);
        let mut pools = self.pools.lock().unwrap();
        let (slots, stride) = match pools.last() {
            Some(&(at, n, s)) if n >= slots && s >= stride => return Ok(at),
            Some(&(_, n, s)) => (slots.max(n), stride.max(s)),
            None => (slots, stride),
        };
        let first = (zlocm_ptx::LDS_POOL_FLAGS + 4 * slots).next_multiple_of(256);
        let bytes = first as usize + slots as usize * stride as usize;
        let _relaxed = ctx::RelaxedCapture::new(d);
        let mut at = 0;
        let header = [slots, stride, first];
        // SAFETY: a new allocation of `bytes`, its flags zeroed and its header written from `header`.
        ctx::check(unsafe {
            match (d.cuMemAlloc_v2)(&mut at, bytes) {
                zlocm_cuda::CUDA_SUCCESS => match (d.cuMemsetD8_v2)(at, 0, first as usize) {
                    zlocm_cuda::CUDA_SUCCESS => (d.cuMemcpy)(at, header.as_ptr() as u64, size_of_val(&header)),
                    r => r,
                },
                r => r,
            }
        })?;
        pools.push((at, slots, stride));
        Ok(at)
    }
}

impl Loaded {
    /// The CUDA threads of a workgroup of `threads` work-items: its waves', each `threads_per_wave`.
    fn cuda_threads(&self, threads: u32) -> u32 {
        threads.div_ceil(self.wave_size) * self.threads_per_wave
    }

    /// The function a launch with `lds` bytes of LDS runs, the shared memory it asks CUDA for, and the translation
    /// with LDS in global memory when that is the one: the translation with LDS in shared memory while it fits
    /// (allowed above 48 KiB), else the other.
    fn entry(&self, d: &'static Driver, lds: u32) -> Result<(CUfunction, u32, Option<Arc<GlobalLds>>), hipError_t> {
        if lds > self.shared_limit(d)? {
            let g = self.global_lds(d)?;
            return Ok((g.func, zlocm_ptx::LDS_SHARED_BYTES, Some(g)));
        }
        self.allow_shared(d, lds)?;
        Ok((self.func, lds, None))
    }

    /// The translation with LDS in global memory, made at the first call.
    fn global_lds(&self, d: &'static Driver) -> Result<Arc<GlobalLds>, hipError_t> {
        let mut g = self.global.lock().unwrap();
        if let Some(g) = &*g {
            return Ok(g.clone());
        }
        crate::entry::warn_once(&format!(
            "kernel {}: more LDS than a block can have on this GPU, so in global memory",
            self.kernel.name
        ));
        let program = self.program.upgrade().ok_or(hipErrorInvalidResourceHandle)?;
        let (module, func, _) = program.function(d, &self.kernel, true)?;
        let made = Arc::new(GlobalLds { func, module: Arc::new(module), pools: Mutex::default() });
        *g = Some(made.clone());
        Ok(made)
    }

    /// The LDS a workgroup can have in shared memory: what a block can have on the device (`block_shared`) besides
    /// the function's own shared variables. A launch needing more runs the translation with LDS in global memory.
    fn shared_limit(&self, d: &Driver) -> Result<u32, hipError_t> {
        let most = block_shared()?;
        let mut own = 0;
        // SAFETY: a plain query of a loaded function.
        ctx::check(unsafe {
            (d.cuFuncGetAttribute)(&mut own, zlocm_cuda::FUNC_ATTRIBUTE_SHARED_SIZE_BYTES, self.func)
        })?;
        Ok(most.saturating_sub(own.max(0) as u32))
    }

    /// Lets the function use `lds` bytes of shared memory: above 48 KiB CUDA wants it allowed explicitly, up to
    /// `shared_limit`. More is `hipErrorInvalidValue` (launches needing more run with LDS in global memory).
    fn allow_shared(&self, d: &Driver, lds: u32) -> Result<(), hipError_t> {
        if lds <= 48 * 1024 {
            return Ok(());
        }
        if lds > self.shared_limit(d)? {
            return Err(hipErrorInvalidValue);
        }
        let most = zlocm_cuda::FUNC_ATTRIBUTE_MAX_DYNAMIC_SHARED_SIZE_BYTES;
        // SAFETY: a loaded function.
        ctx::check(unsafe { (d.cuFuncSetAttribute)(self.func, most, lds as c_int) })
    }

    /// The dynamic LDS a workgroup of `threads` work-items can have with `blocks` of them on one SM.
    pub fn available_dynamic(&self, blocks: c_int, threads: u32) -> Result<usize, hipError_t> {
        let d = ctx::bind()?;
        let mut n = 0;
        let cuda_threads = self.cuda_threads(threads) as c_int;
        // SAFETY: a loaded function; plain query.
        ctx::check(unsafe { (d.cuOccupancyAvailableDynamicSMemPerBlock)(&mut n, self.func, blocks, cuda_threads) })?;
        // The kernel's static LDS is part of CUDA's dynamic shared memory.
        Ok(n.saturating_sub(self.group_segment_bytes as usize))
    }

    /// How many workgroups of `threads` work-items, with `dynamic` bytes of dynamic LDS, fit on one SM at once.
    pub fn active_blocks(&self, threads: u32, dynamic: usize) -> Result<c_int, hipError_t> {
        let d = ctx::bind()?;
        let (func, lds, _) = self.entry(d, self.group_segment_bytes + dynamic as u32)?;
        let cuda_threads = self.cuda_threads(threads) as c_int;
        let mut n = 0;
        // SAFETY: a loaded function; plain query.
        ctx::check(unsafe {
            (d.cuOccupancyMaxActiveBlocksPerMultiprocessor)(&mut n, func, cuda_threads, lds as usize)
        })?;
        Ok(n)
    }

    /// The grid that fills the device, and the workgroup size (a whole number of waves, at most `limit` when that is
    /// not 0) that keeps the most work-items resident, preferring the larger on ties.
    pub fn potential_block_size(&self, dynamic: usize, limit: c_int) -> Result<(c_int, c_int), hipError_t> {
        let mut max = max_threads(&self.kernel);
        if limit > 0 {
            max = max.min(limit as u32);
        }
        let (mut best, mut best_block, mut best_blocks) = (0, max.min(self.wave_size), 0);
        let mut b = self.wave_size.min(max);
        while b <= max {
            let n = self.active_blocks(b, dynamic)?;
            if n as u32 * b >= best {
                (best, best_block, best_blocks) = (n as u32 * b, b, n);
            }
            b = if b + self.wave_size > max && b < max { max } else { b + self.wave_size };
        }
        let sms = ctx::attribute(ctx::current(), zlocm_cuda::attr::MULTIPROCESSOR_COUNT)?;
        Ok((best_blocks * sms, best_block as c_int))
    }
}

/// The shared memory a block can have on the current device, or none with `ZLOCM_GLOBAL_LDS=1` (the tests' way
/// to have every kernel's LDS in global memory).
fn block_shared() -> Result<u32, hipError_t> {
    static ALL_GLOBAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ALL_GLOBAL.get_or_init(|| std::env::var("ZLOCM_GLOBAL_LDS").is_ok_and(|v| v == "1")) {
        return Ok(0);
    }
    let most = ctx::attribute(ctx::current(), zlocm_cuda::attr::MAX_SHARED_MEMORY_PER_BLOCK_OPTIN)?;
    Ok(most.max(0) as u32)
}

/// The current device's `sm_XY`.
fn sm() -> Result<u32, hipError_t> {
    let dev = ctx::current();
    let major = ctx::attribute(dev, zlocm_cuda::attr::COMPUTE_CAPABILITY_MAJOR)?;
    let minor = ctx::attribute(dev, zlocm_cuda::attr::COMPUTE_CAPABILITY_MINOR)?;
    Ok((major * 10 + minor) as u32)
}

fn driver_version(d: &Driver) -> i32 {
    static VERSION: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *VERSION.get_or_init(|| {
        let mut v = 0;
        // SAFETY: writes one int.
        unsafe { (d.cuDriverGetVersion)(&mut v) };
        v
    })
}

/// The cubin CUDA's JIT makes of `ptx` for the current device; on failure ptxas's log is printed. PTX over 4 MB
/// is compiled one at a time in the process: the JIT takes gigabytes for it (about 10 GB at 19 MB).
fn compile(d: &Driver, name: &str, ptx: String) -> Result<Vec<u8>, hipError_t> {
    let _one = (ptx.len() > 4 << 20).then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()));
    link(d, name, ptx, &[])
}

/// One compile of large PTX at a time in a process (ptxas takes gigabytes for one).
static LARGE: Mutex<()> = Mutex::new(());

/// The cubin of a kernel given in parts (`Module::parts`): each function's relocatable object, from the cache or
/// made by nvPTXCompiler (and cached: other kernels call the same functions), linked with the kernel's PTX. The
/// objects are made on up to `compile_threads()` threads, those of functions over 4 MB of PTX one at a time.
fn compile_parts(
    d: &Driver,
    c: &crate::ptxc::Compiler,
    name: &str,
    parts: &[String],
    sm: u32,
) -> Result<Vec<u8>, hipError_t> {
    let object = |f: &String| -> Result<Vec<u8>, hipError_t> {
        let key = crate::cache::object_key(f, sm, c.version);
        if let Some(o) = crate::cache::load_object(&key) {
            return Ok(o);
        }
        let _one = (f.len() > 4 << 20).then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()));
        // Another thread may have made it meanwhile.
        if let Some(o) = crate::cache::load_object(&key) {
            return Ok(o);
        }
        let o = c.object(f, sm).map_err(|log| {
            eprintln!("zlocm: kernel {name}: nvPTXCompiler failed: {log}");
            hipErrorInvalidImage
        })?;
        crate::cache::store_object(&key, &o);
        Ok(o)
    };
    let functions = &parts[1..];
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Each function's object once made (None: not tried).
    type Made = Mutex<Option<Result<Vec<u8>, hipError_t>>>;
    let objects: Vec<Made> = functions.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..compile_threads().min(functions.len()) {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(f) = functions.get(k) else { break };
                    let r = object(f);
                    let failed = r.is_err();
                    *objects[k].lock().unwrap() = Some(r);
                    if failed {
                        // The others are not needed: stop taking more.
                        next.store(functions.len(), std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let mut done = Vec::with_capacity(objects.len());
    for o in objects {
        match o.into_inner().unwrap() {
            Some(o) => done.push(o?),
            // Not made, as another failed.
            None => return Err(hipErrorInvalidImage),
        }
    }
    let _one = (parts[0].len() > 4 << 20).then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()));
    link(d, name, parts[0].clone(), &done)
}

/// Threads compiling a kernel's functions at once: `ZLOCM_COMPILE_THREADS`, or the cores up to 8 (nvPTXCompiler
/// takes hundreds of MB for one).
fn compile_threads() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::env::var("ZLOCM_COMPILE_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(cores.min(8)).max(1)
    })
}

/// The cubin of `ptx` compiled by CUDA's JIT and linked with the relocatable cubins `objects`.
fn link(d: &Driver, name: &str, ptx: String, objects: &[Vec<u8>]) -> Result<Vec<u8>, hipError_t> {
    let ptx = CString::new(ptx).map_err(|_| hipErrorInvalidImage)?;
    let mut log = vec![0u8; 16384];
    let mut opts = [zlocm_cuda::jit::ERROR_LOG_BUFFER, zlocm_cuda::jit::ERROR_LOG_BUFFER_SIZE_BYTES];
    let mut vals = [log.as_mut_ptr() as *mut c_void, log.len() as *mut c_void];
    let mut state = std::ptr::null_mut();
    let failed = |r, log: &[u8]| {
        let end = log.iter().position(|&b| b == 0).unwrap_or(log.len());
        eprintln!("zlocm: kernel {name}: CUDA JIT failed ({r}): {}", String::from_utf8_lossy(&log[..end]));
        hipErrorInvalidImage
    };
    // SAFETY: the options point at `log`, which outlives the link state; `ptx` is NUL-terminated and it and
    // `objects` outlive the calls that read them; the cubin belongs to the state and is copied before the state is
    // destroyed.
    unsafe {
        ctx::check((d.cuLinkCreate_v2)(2, opts.as_mut_ptr(), vals.as_mut_ptr(), &mut state))?;
        let add = |kind, bytes: &[u8], file: &std::ffi::CStr| {
            (d.cuLinkAddData_v2)(
                state,
                kind,
                bytes.as_ptr() as *mut c_void,
                bytes.len(),
                file.as_ptr(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        let mut r = add(zlocm_cuda::JIT_INPUT_PTX, ptx.as_bytes_with_nul(), c"kernel.ptx");
        for o in objects {
            if r == zlocm_cuda::CUDA_SUCCESS {
                r = add(zlocm_cuda::JIT_INPUT_CUBIN, o, c"function.cubin");
            }
        }
        let (mut cubin, mut size) = (std::ptr::null_mut(), 0usize);
        let r = if r == zlocm_cuda::CUDA_SUCCESS { (d.cuLinkComplete)(state, &mut cubin, &mut size) } else { r };
        let out = if r == zlocm_cuda::CUDA_SUCCESS {
            Ok(std::slice::from_raw_parts(cubin as *const u8, size).to_vec())
        } else {
            Err(failed(r, &log))
        };
        (d.cuLinkDestroy)(state);
        out
    }
}

/// Loads a compiled module.
fn load_image(d: &Driver, cubin: &[u8]) -> Result<CUmodule, hipError_t> {
    let mut module = std::ptr::null_mut();
    let (none, values) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: `cubin` is a whole cubin; no options.
    ctx::check(unsafe { (d.cuModuleLoadDataEx)(&mut module, cubin.as_ptr() as *const c_void, 0, none, values) })?;
    Ok(module)
}

/// A file-name-safe prefix of a kernel name, made unique by a hash of the whole name.
fn short(name: &str) -> String {
    let mut h = DefaultHasher::new();
    name.hash(&mut h);
    let prefix: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(80).collect();
    format!("{prefix}-{:08x}", h.finish() as u32)
}

fn dump(file: &str, data: &[u8]) {
    let Some(dir) = std::env::var_os("ZLOCM_DUMP") else { return };
    let path = std::path::Path::new(&dir).join(file);
    if path.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, data)) {
        eprintln!("zlocm: dumping {}: {e}", path.display());
    }
}

/// A `hipFunction_t`: a kernel of a program, while the program is loaded.
pub struct Function {
    program: Weak<Program>,
    pub name: String,
}

/// Addresses of the function handles handed out, which live for the rest of the process.
static FUNCTIONS: Mutex<Option<HashSet<usize>>> = Mutex::new(None);

impl Function {
    /// A new handle of kernel `name` of `program`.
    pub fn handle(program: &Arc<Program>, name: String) -> hipFunction_t {
        let p = Box::into_raw(Box::new(Function { program: Arc::downgrade(program), name }));
        FUNCTIONS.lock().unwrap().get_or_insert_with(HashSet::new).insert(p as usize);
        p as hipFunction_t
    }

    /// The function of `p`, if it is a function handle.
    pub fn of_handle<'a>(p: *const c_void) -> Option<&'a Function> {
        // SAFETY: a recorded address is a Box of Function that is never freed.
        FUNCTIONS
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|f| f.contains(&(p as usize)))
            .then(|| unsafe { &*(p as *const Function) })
    }

    /// The program; `hipErrorInvalidResourceHandle` once its module is unloaded.
    pub fn program(&self) -> Result<Arc<Program>, hipError_t> {
        self.program.upgrade().ok_or(hipErrorInvalidResourceHandle)
    }

    /// The program's address: its module handle.
    pub fn module(&self) -> *mut c_void {
        self.program.as_ptr() as *mut c_void
    }

    /// The kernel loaded on the current device.
    pub fn load(&self) -> Result<Arc<Loaded>, hipError_t> {
        self.program()?.load(&self.name)
    }
}

/// Name of a NUL-terminated C string.
pub fn c_name(p: *const c_char) -> Result<String, hipError_t> {
    if p.is_null() {
        return Err(hipErrorInvalidValue);
    }
    // SAFETY: a NUL-terminated string, by the HIP API's contract.
    Ok(unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned())
}
