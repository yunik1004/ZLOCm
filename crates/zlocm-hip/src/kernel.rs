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
use zlocm_cuda::{CUfunction, CUmodule, CUstream, Driver, KernelNodeParams};
use zlocm_hip_sys::*;
use zlocm_loader::kernel::{Arg, Kernel};

/// `__CudaFatBinaryWrapper`, which hipcc emits for each binary and passes to `__hipRegisterFatBinary`.
#[repr(C)]
struct FatBinaryWrapper {
    magic: u32,
    version: u32,
    binary: *const u8,
    reserved: usize,
}

/// "HIPF".
const WRAPPER_MAGIC: u32 = 0x4849_5046;

/// What a derived program is made of: its code's hash, the functions it calls and the other programs whose images
/// it places beside the parent's (their hashes), by their distance in device memory from the parent's image.
type Derivation = (u64, Vec<u64>, Vec<(u64, u64)>);

pub(crate) const INVALID_CLUSTER_SIZE: hipError_t = 1054; // hipErrorInvalidClusterSize in HIP 7.14.

#[derive(PartialEq, Eq, Hash)]
struct TranslationKey {
    name: String,
    device: c_int,
    stack: Option<u64>,
    cluster: Option<[u32; 3]>,
}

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
    /// Managed globals of a standalone module, shared by the device images.
    managed: Mutex<HashMap<String, (DeviceImage, usize)>>,
    /// Kernels translated and loaded, including launch-dependent kernel variants.
    loaded: Mutex<HashMap<TranslationKey, Arc<Loaded>>>,
    /// The modules handle of the fat binary it is the program of, whose managed variables it points at.
    fat_binary: std::sync::OnceLock<usize>,
    /// For a program made of another's image and a module's code (`with_code_calling`): that program, whose image
    /// in device memory it runs on.
    parent: Option<Weak<Program>>,
    /// The programs made of this one's image and a module's code, by that code's hash and the functions it
    /// calls.
    derived: Mutex<HashMap<Derivation, Arc<Program>>>,
    /// The code object a module was loaded from (`hipModuleLoadData`, `hipModuleLoad`), for its kernels to be
    /// translated with another program's functions they call (`with_code_calling`).
    pub source: std::sync::OnceLock<Arc<Vec<u8>>>,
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
    /// Sampled translations indexed by separate cluster blocks and the LDS backing.
    sampled: Mutex<[Option<(Module, CUfunction)>; 4]>,
    /// Alternate translation for clustered workgroups that need separate CUDA blocks.
    cluster_blocks: Mutex<ClusterModules>,
    /// The base translation already requires separate CUDA blocks (a split barrier or 16 workgroups).
    base_cluster_blocks: bool,
    base_global_lds: bool,
    /// The address of the program's code object in device memory: the entry's `codebase` parameter.
    code_base: u64,
    func: CUfunction,
    /// The module of `func`, loaded while the kernel is.
    _module: Arc<Module>,
    pub kernel: Arc<Kernel>,
    kernarg_bytes: u32,
    group_segment_bytes: u32,
    threads_per_wave: u32,
    wave_size: u32,
    /// Whether it has a dynamic stack and recurses (`stack::reserve`).
    recursive: bool,
    /// The program, for the translation with LDS in global memory.
    program: Weak<Program>,
}

/// A kernel translated with its LDS in global memory (`zlocm_ptx::Module::global_lds`), and the device's pool of
/// LDS slots (`zlocm_ptx::LDS_POOL_FLAGS`) its launches take.
struct GlobalLds {
    func: CUfunction,
    _module: Arc<Module>,
    pool: u64,
}

#[derive(Default)]
struct ClusterModules {
    shared_lds: Option<(Module, CUfunction)>,
    global_lds: Option<(Module, CUfunction)>,
}

// SAFETY: CUDA function handles may be used from any thread.
unsafe impl Send for Loaded {}
unsafe impl Sync for Loaded {}
// SAFETY: as for `Loaded`.
unsafe impl Send for GlobalLds {}
unsafe impl Sync for GlobalLds {}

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
            managed: Mutex::default(),
            loaded: Mutex::default(),
            fat_binary: Default::default(),
            parent: None,
            derived: Mutex::default(),
            source: Default::default(),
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

    /// This program's image with the kernels of the code object `code` (a module's) placed past it, to be
    /// translated as one program: their calls through a pointer may go to any of the functions at `targets`
    /// (addresses on the current device, in this program's image or in one of `beside`'s), as to any whose address
    /// the image holds. Each program beside has its image placed between the two, its code displaced
    /// (`Image::displaced`) by the distance of its own copy in device memory, wherever that lies: its functions run
    /// at their addresses, on their program's memory. The kernels run on this program's image in device memory.
    pub fn with_code_calling(
        self: &Arc<Self>,
        code: &[u8],
        targets: &[u64],
        beside: &[Arc<Program>],
    ) -> Result<Arc<Program>, hipError_t> {
        let base = self.device_image()?;
        let bases = beside.iter().map(|p| p.device_image()).collect::<Result<Vec<u64>, _>>()?;
        let mut h = DefaultHasher::new();
        code.hash(&mut h);
        let placed = beside.iter().zip(&bases).map(|(p, &b)| (p.hash, b.wrapping_sub(base))).collect();
        let key = (h.finish(), targets.iter().map(|t| t.wrapping_sub(base)).collect(), placed);
        if let Some(p) = self.derived.lock().unwrap().get(&key) {
            return Ok(p.clone());
        }
        let own = Program::new(code)?;
        let mut image = self.image.clone();
        let mut at = self.image.size.next_multiple_of(0x1_0000);
        // Each program beside: (its base on the device, where it lies in the image, its size).
        let mut regions = Vec::new();
        for (other, &b) in beside.iter().zip(&bases) {
            let o = &other.image;
            image.segments.extend(o.segments.iter().map(|(a, d)| (a + at, d.clone())));
            image.executable.extend(o.executable.iter().map(|(a, e)| (a + at, e + at)));
            image.functions.extend(o.functions.iter().map(|f| f + at));
            image.displaced.push((at, at + o.size, b.wrapping_sub(base).wrapping_sub(at) as i64));
            if crate::entry::tracing() {
                eprintln!("zlocm: calling into a program {} bytes from the kernel's", b.wrapping_sub(base) as i64);
            }
            regions.push((b, at, o.size));
            at = (at + o.size).next_multiple_of(0x1_0000);
        }
        let shift = at;
        // Offsets are 32-bit in translation; the images are far smaller.
        if shift + own.image.size > u64::from(u32::MAX) {
            return Err(hipErrorInvalidDeviceFunction);
        }
        let offset = |t: u64| {
            if (base..base + self.image.size).contains(&t) {
                return Some(t - base);
            }
            regions.iter().find(|&&(b, _, n)| (b..b + n).contains(&t)).map(|&(b, at, _)| at + (t - b))
        };
        let offsets = targets.iter().map(|&t| offset(t)).collect::<Option<Vec<u64>>>();
        let offsets = offsets.ok_or(hipErrorInvalidDeviceFunction)?;
        image.segments.extend(own.image.segments.iter().map(|(a, d)| (a + shift, d.clone())));
        image.executable.extend(own.image.executable.iter().map(|(a, e)| (a + shift, e + shift)));
        image.functions.extend(own.image.functions.iter().map(|f| f + shift));
        // Not loaded (each program's own image is): the relocation only names the target as a function whose address
        // the code may hold; of the programs beside, only the targets are candidates.
        image.relative.extend(offsets.iter().map(|&t| (u64::MAX, t as i64)));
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
        (self.hash, &key).hash(&mut h);
        let p = Arc::new(Program {
            kernels,
            hash: h.finish(),
            image,
            copies: Mutex::default(),
            managed: Mutex::default(),
            loaded: Mutex::default(),
            fat_binary: Default::default(),
            parent: Some(Arc::downgrade(self)),
            derived: Mutex::default(),
            source: Default::default(),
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

    /// The address of the image on the current device, copied there on first use. Kernels read constants and
    /// global variables through it.
    pub(crate) fn device_image(&self) -> Result<u64, hipError_t> {
        if let Some(parent) = &self.parent {
            return parent.upgrade().ok_or(hipErrorInvalidResourceHandle)?.device_image();
        }
        let d = ctx::bind()?;
        let device = ctx::current();
        let mut copies = self.copies.lock().unwrap();
        if let Some(c) = copies.get(&device) {
            return Ok(c.base);
        }
        // ROCr's loader refuses these (and a relocation to an undefined symbol), failing the program's build: CLR's
        // `hipErrorNoBinaryForGpu` (hip_fatbin.cpp, `BuildProgram`).
        if !self.image.unsupported_relocations.is_empty() || self.image.symbolic.iter().any(|r| r.target.is_none()) {
            crate::entry::warn_once(&format!(
                "zlocm: code object {:016x}: relocation types {:?} or undefined symbols: not loaded",
                self.hash, self.image.unsupported_relocations
            ));
            return Err(hipErrorNoBinaryForGpu);
        }
        let mut bytes = vec![0u8; self.image.size.max(1) as usize];
        let _relaxed = ctx::RelaxedCapture::new(d);
        let mut base = 0;
        // SAFETY: plain allocation of the image's size.
        ctx::check(unsafe { (d.cuMemAlloc_v2)(&mut base, bytes.len()) })?;
        // Freed on drop, should the copy fail.
        let copy = DeviceImage { device, base };
        self.write_device_image(d, device, base, &mut bytes)?;
        copy_apart(d, base, &bytes)?;
        copies.insert(device, copy);
        Ok(base)
    }

    /// Looks up a standalone module's device image without allocating or changing the current device.
    pub(crate) fn existing_device_image(&self, device: c_int) -> Option<u64> {
        self.copies.lock().unwrap().get(&device).map(|copy| copy.base)
    }

    /// Rebuilds a standalone module's original relocated bytes for a loader's host address query.
    pub(crate) fn host_device_image(&self, base: u64, bytes: &mut [u8]) -> Result<(), hipError_t> {
        if bytes.len() as u64 != self.image.size.max(1) {
            return Err(hipErrorInvalidValue);
        }
        bytes.fill(0);
        self.write_device_image(ctx::bind()?, ctx::current(), base, bytes)
    }

    fn write_device_image(&self, d: &Driver, device: c_int, base: u64, bytes: &mut [u8]) -> Result<(), hipError_t> {
        for (addr, data) in &self.image.segments {
            bytes[*addr as usize..*addr as usize + data.len()].copy_from_slice(data);
        }
        for &(off, addend) in &self.image.relative {
            let v = base.wrapping_add(addend as u64);
            if let Some(w) = bytes.get_mut(off as usize..off as usize + 8) {
                w.copy_from_slice(&v.to_le_bytes());
            }
        }
        for r in &self.image.symbolic {
            use zlocm_loader::kernel::SymbolicKind::*;
            let v = base.wrapping_add(r.target.unwrap_or_default()).wrapping_add(r.addend as u64);
            let (word, at) = match r.kind {
                Abs64 => (v.to_le_bytes().to_vec(), 8),
                Abs32Lo | Abs32 => ((v as u32).to_le_bytes().to_vec(), 4),
                Abs32Hi => (((v >> 32) as u32).to_le_bytes().to_vec(), 4),
            };
            if let Some(w) = bytes.get_mut(r.offset as usize..r.offset as usize + at) {
                w.copy_from_slice(&word);
            }
        }
        // The device pointers of managed variables, to their memory.
        if let Some(&modules) = self.fat_binary.get() {
            for (name, at) in crate::managed::bind(d, modules)? {
                if let Some(&(_, off, 8)) = self.image.symbols.iter().find(|(n, _, _)| *n == name)
                    && let Some(w) = bytes.get_mut(off as usize..off as usize + 8)
                {
                    w.copy_from_slice(&at.to_le_bytes());
                }
            }
        } else {
            self.bind_managed(d, device, bytes)?;
        }
        Ok(())
    }

    /// Device address and size of the global variable `name` on the current device.
    pub fn global(&self, name: &str) -> Result<(u64, usize), hipError_t> {
        let &(_, addr, size) = self.image.symbols.iter().find(|(n, _, _)| n == name).ok_or(hipErrorNotFound)?;
        let base = self.device_image()?;
        Ok(self.managed_address(name).unwrap_or((base + addr, size as usize)))
    }

    /// A standalone module's managed allocation, independent of the current device.
    pub fn managed_global(&self, name: &str) -> Result<(u64, usize), hipError_t> {
        let _ = self.device_image()?;
        self.managed_address(name).ok_or(hipErrorNotFound)
    }

    fn managed_address(&self, name: &str) -> Option<(u64, usize)> {
        self.managed.lock().unwrap().get(name).map(|(allocation, size)| (allocation.base, *size))
    }

    fn bind_managed(&self, d: &Driver, device: c_int, image: &mut [u8]) -> Result<(), hipError_t> {
        let mut managed = self.managed.lock().unwrap();
        let mut new = HashMap::new();
        for (initializer, offset, size) in &self.image.symbols {
            let Some(name) = initializer.strip_suffix(".managed") else { continue };
            // HIP uses an eight-byte device symbol as the pointer slot for each initializer.
            let Some(&(_, slot, 8)) = self.image.symbols.iter().find(|(symbol, _, _)| symbol == name) else {
                continue;
            };
            let start = *offset as usize;
            let size = *size as usize;
            let end = start.checked_add(size).ok_or(hipErrorInvalidImage)?;
            let data = image.get(start..end).ok_or(hipErrorInvalidImage)?;
            let base = if let Some((allocation, _)) = managed.get(name) {
                allocation.base
            } else {
                let mut base = 0;
                // SAFETY: the allocation is globally attached, and DeviceImage owns it on success.
                ctx::check(unsafe { (d.cuMemAllocManaged)(&mut base, size.max(1), 1) })?;
                let allocation = DeviceImage { device, base };
                if !data.is_empty() {
                    copy_apart(d, base, data)?;
                }
                new.insert(name.to_owned(), (allocation, size));
                base
            };
            let slot = slot as usize;
            let end = slot.checked_add(8).ok_or(hipErrorInvalidImage)?;
            image.get_mut(slot..end).ok_or(hipErrorInvalidImage)?.copy_from_slice(&base.to_le_bytes());
        }
        managed.extend(new);
        Ok(())
    }

    /// The program of the fat binary registered as `modules` (the handle `__hipRegisterFatBinary` returned).
    pub fn of_fat_binary(modules: usize) -> Result<Arc<Program>, hipError_t> {
        if let Some(p) = FAT_BINARY_PROGRAMS.lock().unwrap().get_or_insert_with(HashMap::new).get(&modules) {
            return Ok(p.clone());
        }
        // SAFETY: `modules` came from __hipRegisterFatBinary, which boxed the wrapper pointer hipcc passed; the
        // wrapper and its bundle live as long as the binary, which is loaded while its kernels can be launched.
        let wrapper = unsafe { &*(*(modules as *const *const c_void) as *const FatBinaryWrapper) };
        let p = match wrapper.magic {
            WRAPPER_MAGIC => Program::new(unsafe { image_at(wrapper.binary) }?)?,
            crate::kpack::MAGIC if wrapper.version == 1 => {
                let index = u32::try_from(wrapper.reserved).map_err(|_| hipErrorInvalidImage)?;
                // SAFETY: the registered HIPK wrapper and its metadata are in the loaded host binary.
                let image = unsafe { crate::kpack::load(wrapper as *const _ as _, wrapper.binary.cast(), index) }?;
                Program::new(image.bytes())?
            }
            _ => return Err(hipErrorInvalidImage),
        };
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
        self.load_with_cluster(name, None)
    }

    /// Loads a translation specialized for the requested geometry if the kernel has no fixed geometry.
    pub(crate) fn load_with_cluster(
        self: &Arc<Self>,
        name: &str,
        requested: Option<[u32; 3]>,
    ) -> Result<Arc<Loaded>, hipError_t> {
        let d = ctx::bind()?;
        let kernel = self.kernels.get(name).ok_or(hipErrorNotFound)?;
        let cluster = match (kernel.cluster_dims, requested) {
            (Some(fixed), Some(dims)) if fixed != dims => return Err(INVALID_CLUSTER_SIZE),
            (Some(fixed), _) => Some(fixed),
            (None, Some(dims)) if dims != [1; 3] => Some(dims),
            (None, _) => None,
        };
        if let Some(dims) = cluster
            && (ctx::profile().family != zlocm_isa::Family::Gfx12
                || dims.into_iter().try_fold(1u32, u32::checked_mul).is_none_or(|n| n == 0 || n > 16))
        {
            return Err(INVALID_CLUSTER_SIZE);
        }
        // A kernel with a dynamic stack is made for the device's stack size limit at its launch.
        let stack = crate::stack::of(kernel);
        let key = TranslationKey { name: name.to_string(), device: ctx::current(), stack, cluster };
        if let Some(l) = self.loaded.lock().unwrap().get(&key).cloned() {
            if l.recursive {
                crate::stack::reserve(d, stack.unwrap_or(0))?;
            }
            return Ok(l);
        }
        let code_base = self.device_image()?;
        // A kernel whose own LDS is more than a block can have is only made with LDS in global memory.
        let global = kernel.group_segment_fixed_size.max(kernel.descriptor.group_segment_fixed_size) > block_shared()?;
        let mut kernel = kernel.clone();
        if kernel.cluster_dims != cluster {
            Arc::make_mut(&mut kernel).cluster_dims = cluster;
        }
        let made = stack.map(|s| crate::stack::sized(&kernel, s));
        let (module, func, m) =
            self.function(d, made.as_deref().unwrap_or(&kernel), global, global && cluster.is_some())?;
        let module = Arc::new(module);
        let made = match global {
            true => Some(Arc::new(GlobalLds { func, _module: module.clone(), pool: lds_pool(d)? })),
            false => None,
        };
        let l = Arc::new(Loaded {
            sampled: Mutex::default(),
            cluster_blocks: Mutex::default(),
            base_cluster_blocks: m.cluster_blocks,
            base_global_lds: m.global_lds,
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
        cluster_blocks: bool,
    ) -> Result<(Module, CUfunction, zlocm_ptx::Module), hipError_t> {
        let _relaxed = ctx::RelaxedCapture::new(d);
        let sm = sm()?;
        let started = std::time::Instant::now();
        let m = self.translate(kernel, global_lds, cluster_blocks, sm)?;
        let module = Module { module: cubin_module(d, &kernel.name, &m, sm, started)?, device: ctx::current() };
        let mut func = std::ptr::null_mut();
        let entry = CString::new(zlocm_ptx::ENTRY).unwrap();
        // SAFETY: `module` was just loaded; the entry name is NUL-terminated.
        ctx::check(unsafe { (d.cuModuleGetFunction)(&mut func, module.module, entry.as_ptr()) })?;
        Ok((module, func, m))
    }

    /// The PTX translation of `kernel` for `sm`, dumped with `ZLOCM_DUMP`.
    fn translate(
        &self,
        kernel: &Kernel,
        global_lds: bool,
        cluster_blocks: bool,
        sm: u32,
    ) -> Result<zlocm_ptx::Module, hipError_t> {
        let name = &kernel.name;
        let translate = if global_lds && cluster_blocks {
            zlocm_ptx::translate_cluster_global_lds
        } else if cluster_blocks {
            zlocm_ptx::translate_cluster_blocks
        } else if global_lds {
            zlocm_ptx::translate_global_lds
        } else {
            zlocm_ptx::translate
        };
        let m = translate(kernel, &self.image, ctx::profile(), sm)
            .map_err(|e| crate::entry::unimplemented::<hipError_t>(&format!("kernel {name}: {e}")))?;
        let suffix = match kernel.cluster_dims {
            Some([x, y, z]) if m.cluster_blocks && global_lds => format!("-cluster-{x}x{y}x{z}-global-lds"),
            Some([x, y, z]) if m.cluster_blocks => format!("-cluster-{x}x{y}x{z}-blocks"),
            Some([x, y, z]) => format!("-cluster-{x}x{y}x{z}"),
            None if global_lds => "-global-lds".into(),
            _ => String::new(),
        };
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
    if let Some(module) = crate::cache::load(&entry).and_then(|cubin| load_image(d, &cubin, m.uses_clock).ok()) {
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
    load_image(d, &cubin, m.uses_clock)
}

/// The program and kernel name registered for `host_stub`.
pub fn find(host_stub: *const c_void) -> Result<(Arc<Program>, String), hipError_t> {
    registered_stub(host_stub).or_else(|status| {
        if status != hipErrorInvalidDeviceFunction {
            return Err(status);
        }
        let token = rccl_launch_token(host_stub).ok_or(status)?;
        registered_stub(token)
    })
}

fn registered_stub(host_stub: *const c_void) -> Result<(Arc<Program>, String), hipError_t> {
    // The registry stays locked until the program is found: its fat binary is not unregistered meanwhile.
    let r = REGISTRY.lock().unwrap();
    let (m, _, n) =
        r.functions.iter().find(|(_, h, _)| *h == host_stub as usize).ok_or(hipErrorInvalidDeviceFunction)?;
    Ok((Program::of_fat_binary(*m)?, n.clone()))
}

fn rccl_launch_token(address: *const c_void) -> Option<*const c_void> {
    use libloading::os::unix::{Library, RTLD_NOW};
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;
    const RTLD_NOLOAD: i32 = 4;
    let mut info = std::mem::MaybeUninit::uninit();
    // SAFETY: dladdr inspects the address without dereferencing it and writes info on success.
    if unsafe { libc::dladdr(address, info.as_mut_ptr()) } == 0 {
        return None;
    }
    // SAFETY: dladdr succeeded and the caller holds the library containing the referenced address.
    let info = unsafe { info.assume_init() };
    if !std::ptr::eq(address, info.dli_saddr) || info.dli_sname.is_null() || info.dli_fname.is_null() {
        return None;
    }
    // SAFETY: dladdr provides NUL-terminated strings in the loaded ELF image.
    let (name, file) = unsafe { (CStr::from_ptr(info.dli_sname), CStr::from_ptr(info.dli_fname)) };
    let name = name.to_str().ok()?;
    if !name.starts_with("_Z") || !(name.contains("ncclDevKernel_Generic_") || name.contains("ncclSymkDevKernel_")) {
        return None;
    }
    // SAFETY: RTLD_NOLOAD does not load code, and the resolver checks that this is one of the replacement's tokens.
    unsafe {
        let flags = RTLD_NOW | RTLD_NOLOAD;
        let lib = Library::open(Some(OsStr::from_bytes(file.to_bytes())), flags)
            .or_else(|_| {
                // A copy relocation can place a token in the executable that references it.
                Library::open(Some("librccl.so.1"), flags)
            })
            .ok()?;
        let resolve =
            lib.get::<unsafe extern "C" fn(*const c_void) -> *const c_void>(b"zlocmRcclResolveLaunchToken\0").ok()?;
        let token = resolve(address);
        (!token.is_null()).then_some(token)
    }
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

/// The bytes of the ELF, Clang bundle or single LLVM offload record at `p`, using the size in its own headers.
///
/// # Safety
/// `p` must point to such an image, valid for the program's lifetime.
pub unsafe fn image_at(p: *const u8) -> Result<&'static [u8], hipError_t> {
    let peek = |at: usize, len: usize| unsafe { std::slice::from_raw_parts(p.add(at), len) }.to_vec();
    let magic = peek(0, 4);
    let len = if magic == b"\x7fELF" {
        let head = peek(0, 64);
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
    } else if magic == zlocm_loader::OFFLOAD_MAGIC {
        // A compressed record can be shorter than an ELF header.
        zlocm_loader::offload_record_size(&peek(0, 40))
            .map_err(|_| hipErrorInvalidImage)?
            .ok_or(hipErrorInvalidImage)?
    } else {
        zlocm_loader::bundle::length(peek).map_err(|_| hipErrorInvalidImage)?
    };
    Ok(unsafe { std::slice::from_raw_parts(p, len) })
}

/// `HIP_LAUNCH_PARAM_*` keys of `hipModuleLaunchKernel`'s `extra`.
pub(crate) const LAUNCH_PARAM_BUFFER_POINTER: usize = 1;
pub(crate) const LAUNCH_PARAM_BUFFER_SIZE: usize = 2;
pub(crate) const LAUNCH_PARAM_END: usize = 3;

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

    /// The pointer and length of the packed buffer when an extra list supplies the arguments.
    pub(crate) fn extra_buffer(&self) -> Result<Option<(*const u8, usize)>, hipError_t> {
        let Self::Extra(e) = *self else { return Ok(None) };
        let (mut buf, mut size) = (std::ptr::null::<u8>(), 0usize);
        let mut i = 0;
        loop {
            // SAFETY: HIP's contract supplies a key/value list ending with HIP_LAUNCH_PARAM_END.
            let key = unsafe { *e.add(i) } as usize;
            match key {
                LAUNCH_PARAM_BUFFER_POINTER => buf = unsafe { *e.add(i + 1) } as *const u8,
                // SAFETY: the value for this key points at the buffer's size.
                LAUNCH_PARAM_BUFFER_SIZE => size = unsafe { *(*e.add(i + 1) as *const usize) },
                LAUNCH_PARAM_END => return Ok(Some((buf, size))),
                _ => return Err(hipErrorInvalidValue),
            }
            i += 2;
        }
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
            Args::Extra(_) => {
                let (buf, size) = self.extra_buffer()?.unwrap();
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
    packet: [u8; zlocm_ptx::PACKET_PARAM_BYTES],
    code_base: u64,
    /// The LDS pool, for a translation with LDS in global memory (its fourth parameter); else unused.
    lds_pool: u64,
    /// Bytes of stream-ordered storage for a cooperative cluster's barrier records.
    pub(crate) cluster_bytes: usize,
}

impl Prepared {
    /// Supplies the published AMD packet to kernels that read the dispatch pointer.
    pub(crate) fn aql_packet(&mut self, packet: &[u8; zlocm_ptx::PACKET_BYTES]) {
        self.packet[zlocm_ptx::PACKET_BYTES..].copy_from_slice(packet);
    }

    fn sampled_entry(&self, d: &Driver) -> Result<CUfunction, hipError_t> {
        let global_lds = self.lds_pool != 0;
        let separate = self.cluster_bytes != 0;
        let mut loaded = self.loaded.sampled.lock().unwrap();
        let slot = &mut loaded[usize::from(separate) * 2 + usize::from(global_lds)];
        if let Some((_, func)) = slot.as_ref() {
            return Ok(*func);
        }
        let started = std::time::Instant::now();
        let kernel = &self.loaded.kernel;
        let sm = sm()?;
        let translated =
            zlocm_ptx::translate_sampled(kernel, &self.program.image, ctx::profile(), sm, global_lds, separate)
                .map_err(|_| hipErrorNotSupported)?;
        let module =
            Module { module: cubin_module(d, &kernel.name, &translated, sm, started)?, device: ctx::current() };
        let name = CString::new(zlocm_ptx::ENTRY).unwrap();
        let mut func = std::ptr::null_mut();
        // SAFETY: the module is live and defines the entry's NUL-terminated name.
        ctx::check(unsafe { (d.cuModuleGetFunction)(&mut func, module.module, name.as_ptr()) })?;
        if !global_lds {
            let max = function_shared_limit(d, func)?;
            // SAFETY: the sampled entry's dynamic shared-memory limit includes its own static allocation.
            ctx::check(unsafe {
                (d.cuFuncSetAttribute)(func, zlocm_cuda::FUNC_ATTRIBUTE_MAX_DYNAMIC_SHARED_SIZE_BYTES, max as c_int)
            })?;
        }
        *slot = Some((module, func));
        Ok(func)
    }

    /// Owns the translation and its device image. The root program owns its derived programs and their modules.
    pub(crate) fn owner(&self) -> Arc<Program> {
        let mut owner = self.program.clone();
        while let Some(parent) = owner.parent.as_ref().and_then(Weak::upgrade) {
            owner = parent;
        }
        owner
    }

    /// Keeps a program for a node edit when the edit cannot attach ownership to the graph.
    pub(crate) fn keep_legacy_graph(&self) {
        static PINNED: Mutex<Vec<Arc<Program>>> = Mutex::new(Vec::new());
        let owner = self.owner();
        let mut pinned = PINNED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !pinned.iter().any(|p| Arc::ptr_eq(p, &owner)) {
            pinned.push(owner);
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

    /// The extra barrier pointer's parameter index and the number of workgroups per logical cluster.
    pub(crate) fn graph_cluster_layout(&self) -> Option<(usize, u32)> {
        (self.cluster_bytes != 0).then(|| {
            let groups = self.loaded.kernel.cluster_dims.unwrap().into_iter().product();
            (3 + usize::from(self.lds_pool != 0), groups)
        })
    }

    pub(crate) fn profile_hint(&self) -> crate::profiler_ext::Hint {
        let k = &self.loaded.kernel;
        let mut args = Vec::new();
        for a in k.args.iter().filter(|a| !a.hidden()) {
            let offset = a.offset as usize;
            let size = a.size as usize;
            let Some(bytes) = self.kernarg.get(offset..offset + size) else { continue };
            args.extend_from_slice(&a.size.to_ne_bytes());
            args.extend_from_slice(bytes);
        }
        let packet = &self.packet;
        let block = std::array::from_fn::<_, 3, _>(|i| {
            u32::from(u16::from_ne_bytes(packet[4 + i * 2..6 + i * 2].try_into().unwrap()))
        });
        let [cx, cy, cz] = if self.cluster_bytes == 0 { k.cluster_dims.unwrap_or([1; 3]) } else { [1; 3] };
        crate::profiler_ext::Hint {
            name: CString::new(k.name.as_str()).ok(),
            args: (!args.is_empty()).then(|| args.into_boxed_slice()),
            dims: Some([self.grid.x * cx, self.grid.y * cy, self.grid.z * cz, block[0], block[1], block[2]]),
            ..Default::default()
        }
    }

    pub(crate) fn node_params(&self, params: *mut *mut c_void) -> KernelNodeParams {
        KernelNodeParams {
            func: self.func,
            grid_dim_x: self.grid.x,
            grid_dim_y: self.grid.y,
            grid_dim_z: self.grid.z,
            block_dim_x: self.threads,
            block_dim_y: 1,
            block_dim_z: 1,
            shared_mem_bytes: self.lds,
            kernel_params: params,
            extra: std::ptr::null_mut(),
        }
    }

    /// Launches it on `stream`, as a cooperative launch when `cooperative`.
    pub fn launch(&mut self, stream: CUstream, cooperative: bool) -> hipError_t {
        self.launch_with_prefetch(stream, cooperative, None)
    }

    pub(crate) fn launch_with_prefetch(
        &mut self,
        stream: CUstream,
        cooperative: bool,
        prefetch: Option<&crate::prefetch::Config>,
    ) -> hipError_t {
        use crate::imp::graph_resources;
        let d = match ctx::bind() {
            Ok(d) => d,
            Err(e) => return e,
        };
        let mut capturing = 0;
        // SAFETY: a stream of the current context, or a null or special one, which CUDA answers for.
        let captured = unsafe { (d.cuStreamIsCapturing)(stream, &mut capturing) } == 0
            && capturing == hipStreamCaptureStatusActive;
        let prefetch = match prefetch.filter(|_| capturing == 0) {
            Some(config) => Some((ctx::tri!(crate::prefetch::kernel(d)), config)),
            None => None,
        };
        let hold = if captured {
            let graph = match graph_resources::capturing(d, stream) {
                Ok(Some(graph)) => graph,
                Ok(None) => return hipErrorStreamCaptureInvalidated,
                Err(e) => return e,
            };
            match graph_resources::retain(d, graph, self.owner()) {
                Ok(hold) => Some(hold),
                Err(e) => return e,
            }
        } else {
            None
        };
        // A CU-masked stream's kernels run on its SM partition (`imp::cumask`), unless captured.
        let partition =
            if capturing == 0 { ctx::tri!(crate::imp::cumask::partition_of(d, stream, cooperative)) } else { None };
        let separate = self.cluster_bytes != 0;
        let (g, threads, lds) = (self.grid, self.threads, self.lds);
        let partition_sms = match (&partition, separate) {
            (Some(part), true) => {
                let sms = ctx::tri!(part.sm_count(d));
                ctx::tri!(check_cooperative_occupancy(d, self.func, g, threads, lds, Some(sms)));
                Some(sms)
            }
            _ => None,
        };
        let mut cluster_address = 0;
        if separate && captured {
            ctx::tri!(crate::imp::graph::remember_wide_launch(d, self));
        } else if separate {
            // SAFETY: the launch stream orders allocation and initialization before the kernel.
            let code = unsafe { (d.cuMemAllocAsync)(&mut cluster_address, self.cluster_bytes, stream) };
            if code != 0 {
                return ctx::hip(code);
            }
            let zeroed = unsafe { (d.cuMemsetD8Async)(cluster_address, 0, self.cluster_bytes, stream) };
            if zeroed != 0 {
                // SAFETY: the stream still owns the allocated barrier record.
                unsafe { (d.cuMemFreeAsync)(cluster_address, stream) };
                return ctx::hip(zeroed);
            }
        }
        let loaded = self.loaded.clone();
        let hint = if crate::profiler_ext::active() { self.profile_hint() } else { Default::default() };
        let mut sample_buffer = crate::pc_sampling::buffer();
        let variant = if sample_buffer != 0 && !cooperative && !captured { self.sampled_entry(d).ok() } else { None };
        let variant = variant.filter(|&sample| {
            (lds <= 48 * 1024 || function_shared_limit(d, sample).is_ok_and(|limit| lds <= limit))
                && (!separate || check_cooperative_occupancy(d, sample, g, threads, lds, partition_sms).is_ok())
        });
        let sampled = variant.is_some();
        let func = variant.unwrap_or(self.func);
        let [kernarg, packet, code_base, lds_pool] = self.params();
        let mut params = [kernarg, packet, code_base, lds_pool, std::ptr::null_mut(), std::ptr::null_mut()];
        let extra_slot = if self.lds_pool == 0 { 3 } else { 4 };
        if separate {
            params[extra_slot] = (&raw mut cluster_address).cast();
        }
        if sampled {
            params[extra_slot + usize::from(separate)] = (&raw mut sample_buffer).cast();
        }
        let p = params.as_mut_ptr();
        let result = crate::tracer::dispatch(stream, &loaded.kernel.name, hint, || {
            let launch = |on: CUstream| {
                if let Some((entry, config)) = prefetch {
                    let status = crate::prefetch::enqueue(d, entry, on, config);
                    if status != 0 {
                        return status;
                    }
                }
                // SAFETY: the parameters match the entry's; CUDA copies them at launch.
                unsafe {
                    if cooperative || separate {
                        (d.cuLaunchCooperativeKernel)(func, g.x, g.y, g.z, threads, 1, 1, lds, on, p)
                    } else {
                        (d.cuLaunchKernel)(func, g.x, g.y, g.z, threads, 1, 1, lds, on, p, std::ptr::null_mut())
                    }
                }
            };
            let status = if captured && (separate || cooperative) {
                graph_resources::capture_cooperative(d, stream, &self.node_params(p))
            } else {
                ctx::hip(match &partition {
                    Some(part) => part.run(d, stream, launch),
                    None => launch(stream),
                })
            };
            if status == hipSuccess
                && let Some(hold) = hold
            {
                hold.commit();
            }
            if status == hipSuccess && sampled {
                crate::pc_sampling::mark_attached();
            }
            status
        });
        if captured && (separate || cooperative) && result != hipSuccess {
            // The capture could contain a partially configured kernel node.
            crate::imp::capture::invalidate(&[stream as usize]);
        }
        if separate && !captured {
            // SAFETY: CUDA orders the free after the kernel, or after initialization if the launch failed.
            let freed = unsafe { (d.cuMemFreeAsync)(cluster_address, stream) };
            if result == hipSuccess {
                return ctx::hip(freed);
            }
        }
        result
    }
}

/// Launches `l` with a grid of `grid` workgroups of `block` work-items.
pub fn launch(l: &Arc<Loaded>, grid: dim3, block: dim3, shared: u32, stream: CUstream, args: Args) -> hipError_t {
    launch_configured(l, grid, block, shared, stream, args, None)
}

pub(crate) fn launch_configured(
    l: &Arc<Loaded>,
    grid: dim3,
    block: dim3,
    shared: u32,
    stream: CUstream,
    args: Args,
    prefetch: Option<&crate::prefetch::Config>,
) -> hipError_t {
    match prepare(l, grid, block, shared, args, 0) {
        Ok(mut p) => p.launch_with_prefetch(stream, false, prefetch),
        Err(e) => e,
    }
}

/// Launches `l` over `global` work-items in workgroups of `block`, as OpenCL counts sizes
/// (`hipExtModuleLaunchKernel`): a size that is not a multiple of the workgroup's ends in a partial workgroup.
pub fn launch_global(
    l: &Arc<Loaded>,
    global: [u32; 3],
    block: dim3,
    shared: u32,
    stream: CUstream,
    args: Args,
    packet: Option<&[u8; zlocm_ptx::PACKET_BYTES]>,
) -> hipError_t {
    match prepare_sized(l, Sizes::global(global, block), shared, args, 0) {
        Ok(mut p) => {
            if let Some(packet) = packet {
                p.aql_packet(packet);
            }
            p.launch(stream, false)
        }
        Err(e) => e,
    }
}

/// The sizes of a launch: its workgroups, their work-items, and the grid's work-items (a multiple of the
/// workgroup size in each dimension, unless the launch gave the grid in work-items).
#[derive(Clone, Copy)]
pub struct Sizes {
    pub grid: dim3,
    pub block: dim3,
    pub items: [u64; 3],
}

impl Sizes {
    /// `grid` whole workgroups of `block`.
    pub fn whole(grid: dim3, block: dim3) -> Sizes {
        let items = [grid.x as u64 * block.x as u64, grid.y as u64 * block.y as u64, grid.z as u64 * block.z as u64];
        Sizes { grid, block, items }
    }

    /// `global` work-items in workgroups of `block`, the last of a dimension partial where it does not divide.
    pub fn global(global: [u32; 3], block: dim3) -> Sizes {
        let groups = |g: u32, b: u32| if b == 0 { 0 } else { g.div_ceil(b) };
        let grid = dim(groups(global[0], block.x), groups(global[1], block.y), groups(global[2], block.z));
        Sizes { grid, block, items: global.map(u64::from) }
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
    prepare_sized(l, Sizes::whole(grid, block), shared, args, grid_sync)
}

/// `prepare` for sizes that may end in partial workgroups.
pub fn prepare_sized(
    l: &Arc<Loaded>,
    sizes: Sizes,
    shared: u32,
    args: Args,
    grid_sync: u64,
) -> Result<Prepared, hipError_t> {
    let Sizes { grid, block, items } = sizes;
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
    if threads == 0
        || threads > max_threads(k) as u64
        || items.contains(&0)
        || items.iter().any(|&n| n > u32::MAX as u64)
    {
        return Err(hipErrorInvalidConfiguration);
    }
    let mut kernarg = vec![0u8; l.kernarg_bytes as usize];
    args.write(k, &mut kernarg)?;
    write_hidden(k, &mut kernarg, &sizes, shared, grid_sync)?;
    let lds = l.group_segment_bytes.checked_add(shared).ok_or(hipErrorInvalidValue)?;
    // As AMD's runtime: no more LDS than the architecture's.
    if lds > ctx::profile().lds_per_workgroup {
        return Err(hipErrorInvalidValue);
    }
    let mut cuda_threads = l.cuda_threads(threads as u32);
    let mut launch_grid = grid;
    let mut launch_lds = lds;
    let mut separate = None;
    if let Some([x, y, z]) = k.cluster_dims {
        // HIP 7.14 reports this status for a grid or resource count that cannot hold the requested cluster.
        let blocks = [grid.x, grid.y, grid.z];
        let local = [block.x, block.y, block.z];
        if blocks.into_iter().zip([x, y, z]).any(|(n, dim)| n % dim != 0)
            || items.into_iter().zip(local).any(|(n, dim)| n % u64::from(dim) != 0)
        {
            return Err(INVALID_CLUSTER_SIZE);
        }
        let count = x * y * z;
        let fused_threads = cuda_threads * count;
        let fused_lds = lds.next_multiple_of(16) * count;
        if !l.base_cluster_blocks
            && fused_threads <= 1024
            && fused_lds <= l.shared_limit(d)?
            && fused_threads <= function_max_threads(d, l.func)?
        {
            cuda_threads = fused_threads;
            launch_lds = fused_lds;
            launch_grid = dim(grid.x / x, grid.y / y, grid.z / z);
        } else {
            separate = Some(l.prepare_cluster_blocks(d, grid, cuda_threads, lds, count)?);
        }
    }
    let (func, shared, lds_pool, cluster_bytes) = match separate {
        Some(plan) => plan,
        None => {
            let (func, shared, global) = l.entry(d, launch_lds)?;
            (func, shared, global.map_or(0, |g| g.pool), 0)
        }
    };
    let packet = packet(block, items, lds);
    let code_base = l.code_base;
    Ok(Prepared {
        loaded: l.clone(),
        program,
        func,
        grid: launch_grid,
        threads: cuda_threads,
        lds: shared,
        kernarg,
        packet,
        code_base,
        lds_pool,
        cluster_bytes,
    })
}

/// Writes the hidden arguments of `k` a launch of `sizes` sets, as AMD's runtime does (CLR's
/// `VirtualGPU::submitKernelInternal`): workgroup counts are whole workgroups and the remainders the partial one's
/// size; the hostcall buffer and malloc heap are made on first use; the default queue and completion action,
/// which only OpenCL's device enqueue uses, are 0, as for any HIP kernel; the printf buffer is 0 (HIP's printf is
/// the hostcall's).
fn write_hidden(k: &Kernel, kernarg: &mut [u8], sizes: &Sizes, shared: u32, grid_sync: u64) -> Result<(), hipError_t> {
    let Sizes { block, items, .. } = *sizes;
    // Every HIP launch is a 3-dimensional NDRange (CLR's `ihipLaunchKernelCommand`).
    let dims = 3;
    let put = |b: &mut [u8], a: &Arg, v: u64| {
        let n = a.size.min(8) as usize;
        b[a.offset as usize..a.offset as usize + n].copy_from_slice(&v.to_le_bytes()[..n]);
    };
    let local = [block.x as u64, block.y as u64, block.z as u64];
    for a in k.args.iter().filter(|a| a.hidden()) {
        let v = match a.kind.as_str() {
            "hidden_block_count_x" => items[0] / local[0],
            "hidden_block_count_y" => items[1] / local[1],
            "hidden_block_count_z" => items[2] / local[2],
            "hidden_group_size_x" => local[0],
            "hidden_group_size_y" => local[1],
            "hidden_group_size_z" => local[2],
            "hidden_remainder_x" => items[0] % local[0],
            "hidden_remainder_y" => items[1] % local[1],
            "hidden_remainder_z" => items[2] % local[2],
            "hidden_grid_dims" => dims,
            "hidden_dynamic_lds_size" => shared as u64,
            "hidden_multigrid_sync_arg" => grid_sync,
            "hidden_hostcall_buffer" => crate::hostcall::buffer(ctx::current())?,
            "hidden_heap_v1" => crate::hostcall::heap(ctx::current())?,
            "hidden_private_base" => zlocm_ptx::PRIVATE_APERTURE >> 32,
            "hidden_shared_base" => zlocm_ptx::SHARED_APERTURE >> 32,
            _ => 0,
        };
        put(kernarg, a, v);
    }
    Ok(())
}

/// The launch geometry and the synthetic dispatch pointer contents for HIP launches.
fn packet(block: dim3, items: [u64; 3], lds: u32) -> [u8; zlocm_ptx::PACKET_PARAM_BYTES] {
    let mut packet = [0u8; zlocm_ptx::PACKET_PARAM_BYTES];
    // setup: three dimensions, as every HIP launch has.
    packet[2] = 3;
    for (o, v) in [(4, block.x), (6, block.y), (8, block.z)] {
        packet[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
    }
    for (o, v) in [(12, items[0] as u32), (16, items[1] as u32), (20, items[2] as u32), (28, lds)] {
        packet[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    packet.copy_within(..zlocm_ptx::PACKET_BYTES, zlocm_ptx::PACKET_BYTES);
    packet
}

/// The factor from `device`'s SM clocks to the 1 GHz counter AMD's runtime reports for `s_memtime`
/// (`clockInstructionRate`, CLR's `timeStampFrequency_`), 32.32 fixed point; from the clock rate CUDA reports.
fn clock_scale(device: c_int) -> u64 {
    static SCALES: Mutex<Vec<(c_int, u64)>> = Mutex::new(Vec::new());
    let mut all = SCALES.lock().unwrap();
    if let Some(&(_, k)) = all.iter().find(|(d, _)| *d == device) {
        return k;
    }
    let khz = ctx::attribute(device, zlocm_cuda::attr::CLOCK_RATE).unwrap_or(1_000_000).max(1) as u64;
    let k = (1_000_000u64 << 32) / khz;
    all.push((device, k));
    k
}

/// The current device's pool of LDS slots for translations with LDS in global memory, made when the first is
/// loaded: a slot of the architecture's LDS for every block the device can hold at once, which bounds the
/// workgroups of all such kernels running together. Launches take a free slot each (`zlocm_ptx::LDS_POOL_FLAGS`);
/// nothing is allocated at a launch.
fn lds_pool(d: &'static Driver) -> Result<u64, hipError_t> {
    static POOLS: Mutex<Vec<(c_int, u64)>> = Mutex::new(Vec::new());
    let device = ctx::current();
    let mut pools = POOLS.lock().unwrap();
    if let Some(&(_, at)) = pools.iter().find(|(dev, _)| *dev == device) {
        return Ok(at);
    }
    let per_sm = ctx::attribute(device, zlocm_cuda::attr::MAX_BLOCKS_PER_MULTIPROCESSOR)?;
    let sms = ctx::attribute(device, zlocm_cuda::attr::MULTIPROCESSOR_COUNT)?;
    let slots = (per_sm.max(1) * sms.max(1)) as u32;
    let stride = ctx::profile().lds_per_workgroup.next_multiple_of(256);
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
    pools.push((device, at));
    Ok(at)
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
        let (module, func, _) = program.function(d, &self.kernel, true, false)?;
        let made = Arc::new(GlobalLds { func, _module: Arc::new(module), pool: lds_pool(d)? });
        *g = Some(made.clone());
        Ok(made)
    }

    /// The cooperative variant and bytes of barrier storage for a grid resident on the current device.
    fn prepare_cluster_blocks(
        &self,
        d: &'static Driver,
        grid: dim3,
        threads: u32,
        lds: u32,
        groups: u32,
    ) -> Result<(CUfunction, u32, u64, usize), hipError_t> {
        let device = ctx::current();
        if ctx::attribute(device, zlocm_cuda::attr::COOPERATIVE_LAUNCH)? == 0 {
            return Err(hipErrorNotSupported);
        }
        let mut global = lds > block_shared()?;
        let mut func = self.cluster_entry(d, global)?;
        let mut limit = 0;
        if !global {
            limit = function_shared_limit(d, func)?;
            if lds > limit {
                global = true;
                func = self.cluster_entry(d, true)?;
            }
        }
        if threads > function_max_threads(d, func)? {
            return Err(INVALID_CLUSTER_SIZE);
        }
        let shared = if global { zlocm_ptx::LDS_SHARED_BYTES } else { lds };
        if shared > 48 * 1024 {
            // SAFETY: function is loaded and the queried device limit includes its static shared storage.
            ctx::check(unsafe {
                (d.cuFuncSetAttribute)(func, zlocm_cuda::FUNC_ATTRIBUTE_MAX_DYNAMIC_SHARED_SIZE_BYTES, limit as c_int)
            })?;
        }
        let blocks = check_cooperative_occupancy(d, func, grid, threads, shared, None)?;
        let pool = if global { lds_pool(d)? } else { 0 };
        let cluster_bytes = (blocks / u64::from(groups)) as usize * size_of::<u64>();
        Ok((func, shared, pool, cluster_bytes))
    }

    fn cluster_entry(&self, d: &'static Driver, global: bool) -> Result<CUfunction, hipError_t> {
        if self.base_cluster_blocks && self.base_global_lds == global {
            return Ok(self.func);
        }
        let mut cache = self.cluster_blocks.lock().unwrap();
        let entry = if global { &mut cache.global_lds } else { &mut cache.shared_lds };
        if let Some((_, func)) = entry.as_ref() {
            return Ok(*func);
        }
        let program = self.program.upgrade().ok_or(hipErrorInvalidResourceHandle)?;
        let stack = crate::stack::of(&self.kernel).map(|s| crate::stack::sized(&self.kernel, s));
        let (module, func, _) = program.function(d, stack.as_deref().unwrap_or(&self.kernel), global, true)?;
        *entry = Some((module, func));
        Ok(func)
    }

    /// The LDS a workgroup can have in shared memory: what a block can have on the device (`block_shared`) besides
    /// the function's own shared variables. A launch needing more runs the translation with LDS in global memory.
    fn shared_limit(&self, d: &Driver) -> Result<u32, hipError_t> {
        function_shared_limit(d, self.func)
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

pub(crate) fn check_cooperative_occupancy(
    d: &Driver,
    func: CUfunction,
    grid: dim3,
    threads: u32,
    shared: u32,
    sm_count: Option<u32>,
) -> Result<u64, hipError_t> {
    let blocks = [grid.x, grid.y, grid.z]
        .into_iter()
        .map(u64::from)
        .try_fold(1u64, u64::checked_mul)
        .ok_or(hipErrorCooperativeLaunchTooLarge)?;
    let mut per_sm = 0;
    // SAFETY: the live entry and launch geometry are those to be used by the cooperative launch.
    ctx::check(unsafe {
        (d.cuOccupancyMaxActiveBlocksPerMultiprocessor)(&mut per_sm, func, threads as c_int, shared as usize)
    })?;
    let sms = match sm_count {
        Some(sms) => sms,
        None => ctx::attribute(ctx::current(), zlocm_cuda::attr::MULTIPROCESSOR_COUNT)?.max(0) as u32,
    };
    if blocks > per_sm.max(0) as u64 * u64::from(sms) {
        return Err(hipErrorCooperativeLaunchTooLarge);
    }
    Ok(blocks)
}

fn function_max_threads(d: &Driver, func: CUfunction) -> Result<u32, hipError_t> {
    let mut count = 0;
    // SAFETY: a plain query of a loaded function.
    ctx::check(unsafe { (d.cuFuncGetAttribute)(&mut count, zlocm_cuda::FUNC_ATTRIBUTE_MAX_THREADS_PER_BLOCK, func) })?;
    Ok(count.max(0) as u32)
}

fn function_shared_limit(d: &Driver, func: CUfunction) -> Result<u32, hipError_t> {
    let most = block_shared()?;
    let mut own = 0;
    // SAFETY: a plain query of a loaded function.
    ctx::check(unsafe { (d.cuFuncGetAttribute)(&mut own, zlocm_cuda::FUNC_ATTRIBUTE_SHARED_SIZE_BYTES, func) })?;
    Ok(most.saturating_sub(own.max(0) as u32))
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
fn load_image(d: &Driver, cubin: &[u8], uses_clock: bool) -> Result<CUmodule, hipError_t> {
    let mut module = std::ptr::null_mut();
    let (none, values) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: `cubin` is a whole cubin; no options.
    ctx::check(unsafe { (d.cuModuleLoadDataEx)(&mut module, cubin.as_ptr() as *const c_void, 0, none, values) })?;
    if !uses_clock {
        return Ok(module);
    }
    let name = std::ffi::CString::new(zlocm_ptx::CLOCK_SCALE).unwrap();
    let (mut at, mut bytes) = (0, 0);
    // SAFETY: a lookup in the module just loaded; the constant is there when a kernel reads the clock.
    if unsafe { (d.cuModuleGetGlobal_v2)(&mut at, &mut bytes, module, name.as_ptr()) } == zlocm_cuda::CUDA_SUCCESS {
        // Written once as the module loads, as its other data is, not waiting for the device's work.
        copy_apart(d, at, &clock_scale(ctx::current()).to_le_bytes())?;
    }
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
        let program = self.program.upgrade().ok_or(hipErrorInvalidResourceHandle)?;
        if program.fat_binary.get().is_some() {
            return Ok(program);
        }
        // Graph references may keep the allocations alive after the module's handle has been unregistered.
        Program::of_module(Arc::as_ptr(&program).cast())
    }

    /// The program's address: its module handle.
    pub fn module(&self) -> *mut c_void {
        self.program.as_ptr() as *mut c_void
    }
}

/// The HIP handle a launch of the translation `func` was most likely given, and the kernel: for a kernel of a
/// registered fat binary its host stub, for a module's kernel a function handle handed out for it. For reading back
/// captured launches; a search through every loaded kernel.
pub fn handle_of(func: CUfunction) -> Option<(*const c_void, Arc<Kernel>)> {
    let runs = |l: &Loaded| {
        if l.func == func || l.global.lock().unwrap().as_ref().is_some_and(|g| g.func == func) {
            return true;
        }
        let variants = l.cluster_blocks.lock().unwrap();
        [&variants.shared_lds, &variants.global_lds].into_iter().flatten().any(|(_, variant)| *variant == func)
    };
    let found = |p: &Arc<Program>| {
        let loaded = p.loaded.lock().unwrap();
        loaded.iter().find(|(_, l)| runs(l)).map(|(key, l)| (key.name.clone(), l.kernel.clone()))
    };
    let fat: Vec<(usize, Arc<Program>)> =
        FAT_BINARY_PROGRAMS.lock().unwrap().iter().flatten().map(|(&m, p)| (m, p.clone())).collect();
    for (modules, p) in fat {
        if let Some((name, k)) = found(&p) {
            let registry = crate::extra::REGISTRY.lock().unwrap();
            let stub = registry.functions.iter().find(|(m, _, n)| *m == modules && *n == name).map(|f| f.1);
            return stub.map(|s| (s as *const c_void, k));
        }
    }
    let modules: Vec<Arc<Program>> = MODULES.lock().unwrap().iter().flatten().map(|(_, p)| p.clone()).collect();
    for p in modules {
        if let Some((name, k)) = found(&p) {
            let handles = FUNCTIONS.lock().unwrap();
            // SAFETY: a recorded address is a Box of Function that is never freed.
            let h = handles.iter().flatten().copied().find(|&h| {
                let f = unsafe { &*(h as *const Function) };
                f.name == name && std::ptr::eq(f.program.as_ptr(), Arc::as_ptr(&p))
            });
            return h.map(|h| (h as *const c_void, k));
        }
    }
    None
}

/// Name of a NUL-terminated C string.
pub fn c_name(p: *const c_char) -> Result<String, hipError_t> {
    if p.is_null() {
        return Err(hipErrorInvalidValue);
    }
    // SAFETY: a NUL-terminated string, by the HIP API's contract.
    Ok(unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/kernel.rs"]
mod tests;
