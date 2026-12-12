//! Kernels: from a host stub or a module function to the AMD GPU kernel (of the architecture `ZLOCM_ARCH` picks),
//! its PTX translation loaded into the CUDA context, and its launch. A program is one code object's kernels;
//! translations are made on first launch and kept per program, kernel and device. `ZLOCM_DUMP=DIR` writes each code
//! object a launch needed to `DIR/<hash>.co`, and the PTX of each kernel translated to
//! `DIR/<hash>-<name prefix>-<name hash>.ptx`.

use crate::extra::REGISTRY;
use crate::imp::ctx;
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_int, c_void};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use zlocm_cuda::{CUfunction, CUmodule, CUstream};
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

/// The kernels of one code object, for the reported architecture, and the code object's copy in device memory.
pub struct Program {
    pub kernels: HashMap<String, Arc<Kernel>>,
    /// Hash of the code object.
    hash: u64,
    image: zlocm_loader::kernel::Image,
    /// Load address of the image on each device it was needed on.
    loaded: Mutex<HashMap<c_int, u64>>,
}

/// A kernel translated and loaded on one device.
pub struct Loaded {
    func: CUfunction,
    _module: CUmodule,
    kernel: Arc<Kernel>,
    kernarg_bytes: u32,
    group_segment_bytes: u32,
    threads_per_wave: u32,
    wave_size: u32,
    /// Where the kernel's code object is in device memory: the entry's `codebase` parameter.
    code_base: u64,
    program: Arc<Program>,
    /// The translation with LDS in global memory, made at the first launch needing more LDS than a block can have.
    global: Mutex<Option<Arc<GlobalLds>>>,
}

/// A kernel translated with its LDS in global memory (`zlocm_ptx::Module::global_lds`), and the pools of LDS slots
/// (`zlocm_ptx::LDS_POOL_FLAGS`) its launches take: (device address, slots, bytes per slot), the last the
/// largest. Earlier pools are kept, as launches still running may use them.
struct GlobalLds {
    func: CUfunction,
    _module: CUmodule,
    pools: Mutex<Vec<(u64, u32, u32)>>,
}

// SAFETY: CUDA module and function handles may be used from any thread.
unsafe impl Send for Loaded {}
unsafe impl Sync for Loaded {}
// SAFETY: as for `Loaded`.
unsafe impl Send for GlobalLds {}
unsafe impl Sync for GlobalLds {}

/// The program of each registered fat binary, by its modules handle.
static FAT_BINARY_PROGRAMS: Mutex<Option<HashMap<usize, Arc<Program>>>> = Mutex::new(None);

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
        Ok(Program { kernels, hash, image, loaded: Mutex::new(HashMap::new()) })
    }

    /// The device address the code object is loaded at on the current device: its segments copied, relocations
    /// applied. Kernels read constant data through it; global variables live in it.
    pub fn base(&self) -> Result<u64, hipError_t> {
        let d = ctx::bind()?;
        let dev = ctx::current();
        let mut loaded = self.loaded.lock().unwrap();
        if let Some(&b) = loaded.get(&dev) {
            return Ok(b);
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
        let r = unsafe { (d.cuMemAlloc_v2)(&mut base, bytes.len()) };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        for &(off, addend) in &self.image.relative {
            let v = base.wrapping_add(addend as u64);
            if let Some(w) = bytes.get_mut(off as usize..off as usize + 8) {
                w.copy_from_slice(&v.to_le_bytes());
            }
        }
        // On a stream of its own that does not synchronize with the legacy stream, which may be capturing.
        let mut stream = std::ptr::null_mut();
        // SAFETY: `base` holds `bytes.len()` bytes; the copy has finished when the stream is synchronized.
        let r = unsafe {
            match (d.cuStreamCreate)(&mut stream, 1) {
                0 => {
                    let r = match (d.cuMemcpyAsync)(base, bytes.as_ptr() as u64, bytes.len(), stream) {
                        0 => (d.cuStreamSynchronize)(stream),
                        r => r,
                    };
                    (d.cuStreamDestroy_v2)(stream);
                    r
                }
                r => r,
            }
        };
        if r != zlocm_cuda::CUDA_SUCCESS {
            // SAFETY: allocated above, and not handed out.
            unsafe { (d.cuMemFree_v2)(base) };
            return Err(ctx::hip(r));
        }
        loaded.insert(dev, base);
        Ok(base)
    }

    /// Device address and size of the global variable `name` on the current device.
    pub fn global(&self, name: &str) -> Result<(u64, usize), hipError_t> {
        let &(_, addr, size) = self.image.symbols.iter().find(|(n, _, _)| n == name).ok_or(hipErrorNotFound)?;
        Ok((self.base()? + addr, size as usize))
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
        let p = Arc::new(Program::new(image)?);
        FAT_BINARY_PROGRAMS.lock().unwrap().get_or_insert_with(HashMap::new).insert(modules, p.clone());
        Ok(p)
    }

    /// Drops the program of the fat binary registered as `modules`, which is being unregistered (its handle may be
    /// reused for another).
    pub fn forget(modules: usize) {
        if let Some(c) = FAT_BINARY_PROGRAMS.lock().unwrap().as_mut() {
            c.remove(&modules);
        }
    }

    /// Translates and loads kernel `name` on the current device, once.
    pub fn load(self: &Arc<Self>, name: &str) -> Result<Arc<Loaded>, hipError_t> {
        type Key = (usize, String, c_int);
        static LOADED: Mutex<Option<HashMap<Key, Arc<Loaded>>>> = Mutex::new(None);
        let d = ctx::bind()?;
        let key = (Arc::as_ptr(self) as usize, name.to_string(), ctx::current());
        if let Some(l) = LOADED.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) {
            return Ok(l.clone());
        }
        let kernel = self.kernels.get(name).ok_or(hipErrorNotFound)?.clone();
        let base = self.base()?;
        // A kernel whose own LDS is more than a block can have is only made with LDS in global memory.
        let global = kernel.group_segment_fixed_size.max(kernel.descriptor.group_segment_fixed_size) > block_shared(d)?;
        let (module, func, m) = self.function(d, &kernel, global)?;
        let made = global.then(|| Arc::new(GlobalLds { func, _module: module, pools: Mutex::new(Vec::new()) }));
        let l = Arc::new(Loaded {
            func,
            _module: module,
            kernel,
            kernarg_bytes: m.kernarg_bytes,
            group_segment_bytes: m.group_segment_bytes,
            threads_per_wave: m.threads_per_wave,
            wave_size: m.wave_size,
            code_base: base,
            program: self.clone(),
            global: Mutex::new(made),
        });
        LOADED.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, l.clone());
        Ok(l)
    }

    /// `kernel` translated (with its LDS in global memory when `global_lds`), compiled (or taken from the cache)
    /// and loaded on the current device: its module, entry and translation.
    fn function(
        &self,
        d: &'static zlocm_cuda::Driver,
        kernel: &Kernel,
        global_lds: bool,
    ) -> Result<(CUmodule, CUfunction, zlocm_ptx::Module), hipError_t> {
        let name = &kernel.name;
        let _relaxed = ctx::RelaxedCapture::new(d);
        let sm = sm(d)?;
        let started = std::time::Instant::now();
        let translate = if global_lds { zlocm_ptx::translate_global_lds } else { zlocm_ptx::translate };
        let m = match translate(kernel, &self.image, ctx::profile(), sm) {
            Ok(m) => m,
            Err(e) => {
                return Err(crate::entry::unimplemented::<hipError_t>(&format!("kernel {name}: {e}")));
            }
        };
        let suffix = if global_lds { "-global-lds" } else { "" };
        dump(&format!("{:016x}-{}{suffix}.ptx", self.hash, short(name)), format!("// {name}\n{}", m.ptx).as_bytes());
        let entry = match m.ptx.is_empty() {
            true => crate::cache::parts_key(&m.parts, sm, driver_version(d)),
            false => crate::cache::key(&m.ptx, sm, driver_version(d)),
        };
        let module = match crate::cache::load(&entry).and_then(|cubin| load_image(d, &cubin).ok()) {
            Some(module) => module,
            None => {
                let translated = started.elapsed();
                let lines: usize = match m.ptx.is_empty() {
                    true => m.parts.iter().map(|p| p.lines().count()).sum(),
                    false => m.ptx.lines().count(),
                };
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
                    eprintln!(
                        "zlocm: kernel {name}: translated in {:.1} s, {lines} PTX lines compiled by CUDA in {:.1} s (cached)",
                        translated.as_secs_f64(),
                        compiled.as_secs_f64()
                    );
                }
                load_image(d, &cubin).map_err(ctx::hip)?
            }
        };
        let mut func = std::ptr::null_mut();
        let entry = CString::new(zlocm_ptx::ENTRY).unwrap();
        // SAFETY: `module` was just loaded; the entry name is NUL-terminated.
        let r = unsafe { (d.cuModuleGetFunction)(&mut func, module, entry.as_ptr()) };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        Ok((module, func, m))
    }
}

/// The program and kernel name registered for `host_stub`.
pub fn find(host_stub: *const c_void) -> Result<(Arc<Program>, String), hipError_t> {
    let (modules, name) = {
        let r = REGISTRY.lock().unwrap();
        let (m, _, n) =
            r.functions.iter().find(|(_, h, _)| *h == host_stub as usize).ok_or(hipErrorInvalidDeviceFunction)?;
        (*m, n.clone())
    };
    Ok((Program::of_fat_binary(modules)?, name))
}

/// Device address and size of the variable whose host shadow is `symbol`.
pub fn symbol(symbol: *const c_void) -> Result<(u64, usize), hipError_t> {
    let (modules, name) = {
        let r = REGISTRY.lock().unwrap();
        let (m, _, n) = r.vars.iter().find(|(_, h, _)| *h == symbol as usize).ok_or(hipErrorInvalidSymbol)?;
        (*m, n.clone())
    };
    Program::of_fat_binary(modules)?.global(&name)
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

/// A launch of a translated kernel, ready for CUDA: the entry's three parameters (kernarg bytes, dispatch packet,
/// code base) and its CUDA dimensions.
pub struct Prepared {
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
        let (func, grid, threads, lds) = (self.func, self.grid, self.threads, self.lds);
        let mut params = self.params();
        // SAFETY: the parameters match the entry's; CUDA copies them at launch.
        let r = unsafe {
            if cooperative {
                (d.cuLaunchCooperativeKernel)(
                    func,
                    grid.x,
                    grid.y,
                    grid.z,
                    threads,
                    1,
                    1,
                    lds,
                    stream,
                    params.as_mut_ptr(),
                )
            } else {
                (d.cuLaunchKernel)(
                    func,
                    grid.x,
                    grid.y,
                    grid.z,
                    threads,
                    1,
                    1,
                    lds,
                    stream,
                    params.as_mut_ptr(),
                    std::ptr::null_mut(),
                )
            }
        };
        ctx::hip(r)
    }
}

/// Launches `l` with a grid of `grid` workgroups of `block` work-items.
pub fn launch(l: &Loaded, grid: dim3, block: dim3, shared: u32, stream: CUstream, args: Args) -> hipError_t {
    match prepare(l, grid, block, shared, args, 0) {
        Ok(mut p) => p.launch(stream, false),
        Err(e) => e,
    }
}

/// Whether the kernel takes `hidden_multigrid_sync_arg`, which grid-wide synchronization reads.
pub fn wants_grid_sync(l: &Loaded) -> bool {
    l.kernel.args.iter().any(|a| a.kind == "hidden_multigrid_sync_arg")
}

/// The CUDA launch of `l`; `grid_sync` is the device address `hidden_multigrid_sync_arg` gets.
pub fn prepare(
    l: &Loaded,
    grid: dim3,
    block: dim3,
    shared: u32,
    args: Args,
    grid_sync: u64,
) -> Result<Prepared, hipError_t> {
    let d = ctx::bind()?;
    let k = &l.kernel;
    if crate::entry::tracing() {
        eprintln!(
            "zlocm: launch {} grid {}x{}x{} block {}x{}x{} lds {shared}",
            k.name, grid.x, grid.y, grid.z, block.x, block.y, block.z
        );
    }
    let threads = block.x as u64 * block.y as u64 * block.z as u64;
    // The kernel's own bound (its `amdgpu-flat-work-group-size`), within the device's 1024.
    let limit = match k.max_flat_workgroup_size {
        0 => 1024,
        n => n.min(1024),
    };
    // The grid in work-items, which the dispatch packet holds in 32 bits.
    let items = [grid.x as u64 * block.x as u64, grid.y as u64 * block.y as u64, grid.z as u64 * block.z as u64];
    if threads == 0 || threads > limit as u64 || items.contains(&0) || items.iter().any(|&n| n > u32::MAX as u64) {
        return Err(hipErrorInvalidConfiguration);
    }
    let mut kernarg = vec![0u8; l.kernarg_bytes as usize];
    let put = |b: &mut [u8], a: &Arg, v: u64| {
        let n = a.size.min(8) as usize;
        b[a.offset as usize..a.offset as usize + n].copy_from_slice(&v.to_le_bytes()[..n]);
    };
    match args {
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
    let dims = if grid.z > 1 || block.z > 1 {
        3
    } else if grid.y > 1 || block.y > 1 {
        2
    } else {
        1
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
        put(&mut kernarg, a, v);
    }
    let lds = l.group_segment_bytes + shared;
    // As AMD's runtime: no more LDS than the architecture's.
    if lds > ctx::profile().lds_per_workgroup {
        return Err(hipErrorInvalidValue);
    }
    // HSA kernel dispatch packet: workgroup size, grid size in work-items, group segment size.
    let mut packet = [0u8; zlocm_ptx::PACKET_BYTES];
    for (o, v) in [(4, block.x), (6, block.y), (8, block.z)] {
        packet[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
    }
    for (o, v) in [(12, items[0] as u32), (16, items[1] as u32), (20, items[2] as u32), (28, lds)] {
        packet[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    let waves = threads.div_ceil(l.wave_size as u64) as u32;
    let cuda_threads = waves * l.threads_per_wave;
    let (func, shared, lds_pool) = if lds > l.shared_limit(d)? {
        let g = l.global_lds(d)?;
        (g.func, zlocm_ptx::LDS_SHARED_BYTES, g.pool(d, lds, cuda_threads)?)
    } else {
        l.allow_shared(d, lds)?;
        (l.func, lds, 0)
    };
    Ok(Prepared { func, grid, threads: cuda_threads, lds: shared, kernarg, packet, code_base: l.code_base, lds_pool })
}

impl GlobalLds {
    /// A pool with a slot of `lds` bytes for each workgroup of `threads` CUDA threads that can be resident on the
    /// device at once: the last made, or a new one.
    fn pool(&self, d: &'static zlocm_cuda::Driver, lds: u32, threads: u32) -> Result<u64, hipError_t> {
        let (mut per_sm, mut sms) = (0, 0);
        // SAFETY: plain queries of a loaded function and the current device.
        let r = unsafe {
            match (d.cuOccupancyMaxActiveBlocksPerMultiprocessor)(
                &mut per_sm,
                self.func,
                threads as c_int,
                zlocm_ptx::LDS_SHARED_BYTES as usize,
            ) {
                zlocm_cuda::CUDA_SUCCESS => {
                    (d.cuDeviceGetAttribute)(&mut sms, zlocm_cuda::attr::MULTIPROCESSOR_COUNT, ctx::current())
                }
                r => r,
            }
        };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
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
        let r = unsafe {
            match (d.cuMemAlloc_v2)(&mut at, bytes) {
                zlocm_cuda::CUDA_SUCCESS => match (d.cuMemsetD8_v2)(at, 0, first as usize) {
                    zlocm_cuda::CUDA_SUCCESS => (d.cuMemcpy)(at, header.as_ptr() as u64, size_of_val(&header)),
                    r => r,
                },
                r => r,
            }
        };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        pools.push((at, slots, stride));
        Ok(at)
    }
}

impl Loaded {
    /// The translation with LDS in global memory, made at the first call.
    fn global_lds(&self, d: &'static zlocm_cuda::Driver) -> Result<Arc<GlobalLds>, hipError_t> {
        let mut g = self.global.lock().unwrap();
        if let Some(g) = &*g {
            return Ok(g.clone());
        }
        crate::entry::warn_once(&format!(
            "kernel {}: more LDS than a block can have on this GPU, so in global memory",
            self.kernel.name
        ));
        let (module, func, _) = self.program.function(d, &self.kernel, true)?;
        let made = Arc::new(GlobalLds { func, _module: module, pools: Mutex::new(Vec::new()) });
        *g = Some(made.clone());
        Ok(made)
    }

    /// The LDS a workgroup can have in shared memory: what a block can have on the device (`block_shared`) besides
    /// the function's own shared variables. A launch needing more runs the translation with LDS in global memory.
    fn shared_limit(&self, d: &zlocm_cuda::Driver) -> Result<u32, hipError_t> {
        let most = block_shared(d)?;
        let mut own = 0;
        // SAFETY: a plain query of a loaded function.
        let r = unsafe { (d.cuFuncGetAttribute)(&mut own, zlocm_cuda::FUNC_ATTRIBUTE_SHARED_SIZE_BYTES, self.func) };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        Ok(most.saturating_sub(own.max(0) as u32))
    }

    /// Lets the function use `lds` bytes of shared memory: above 48 KiB CUDA wants it allowed explicitly, up to
    /// `shared_limit`. More is `hipErrorInvalidValue` (launches needing more run with LDS in global memory).
    fn allow_shared(&self, d: &zlocm_cuda::Driver, lds: u32) -> Result<(), hipError_t> {
        if lds <= 48 * 1024 {
            return Ok(());
        }
        if lds > self.shared_limit(d)? {
            return Err(hipErrorInvalidValue);
        }
        // SAFETY: a loaded function.
        let r = unsafe {
            (d.cuFuncSetAttribute)(self.func, zlocm_cuda::FUNC_ATTRIBUTE_MAX_DYNAMIC_SHARED_SIZE_BYTES, lds as c_int)
        };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        Ok(())
    }

    /// The dynamic LDS a workgroup of `threads` work-items can have with `blocks` of them on one SM.
    pub fn available_dynamic(&self, blocks: c_int, threads: u32) -> Result<usize, hipError_t> {
        let d = ctx::bind()?;
        let cuda_threads = threads.div_ceil(self.wave_size) * self.threads_per_wave;
        let mut n = 0;
        // SAFETY: a loaded function; plain query.
        let r =
            unsafe { (d.cuOccupancyAvailableDynamicSMemPerBlock)(&mut n, self.func, blocks, cuda_threads as c_int) };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        // The kernel's static LDS is part of CUDA's dynamic shared memory.
        Ok(n.saturating_sub(self.group_segment_bytes as usize))
    }

    /// How many workgroups of `threads` work-items, with `dynamic` bytes of dynamic LDS, fit on one SM at once.
    pub fn active_blocks(&self, threads: u32, dynamic: usize) -> Result<c_int, hipError_t> {
        let d = ctx::bind()?;
        let lds = self.group_segment_bytes + dynamic as u32;
        // With more LDS than a block can have, the translation with LDS in global memory runs.
        let (func, lds) = if lds > self.shared_limit(d)? {
            (self.global_lds(d)?.func, zlocm_ptx::LDS_SHARED_BYTES)
        } else {
            self.allow_shared(d, lds)?;
            (self.func, lds)
        };
        let cuda_threads = threads.div_ceil(self.wave_size) * self.threads_per_wave;
        let mut n = 0;
        // SAFETY: a loaded function; plain query.
        let r = unsafe {
            (d.cuOccupancyMaxActiveBlocksPerMultiprocessor)(&mut n, func, cuda_threads as c_int, lds as usize)
        };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
        Ok(n)
    }

    /// The grid that fills the device, and the workgroup size (a whole number of waves, at most `limit` when that is
    /// not 0) that keeps the most work-items resident, preferring the larger on ties.
    pub fn potential_block_size(&self, dynamic: usize, limit: c_int) -> Result<(c_int, c_int), hipError_t> {
        let mut max = match self.kernel.max_flat_workgroup_size {
            0 => 1024,
            n => n.min(1024),
        };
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
        let d = ctx::bind()?;
        let mut sms = 0;
        // SAFETY: plain attribute query of the current device.
        unsafe { (d.cuDeviceGetAttribute)(&mut sms, zlocm_cuda::attr::MULTIPROCESSOR_COUNT, ctx::current()) };
        Ok((best_blocks * sms, best_block as c_int))
    }
}

/// The shared memory a block can have on the current device, or none with `ZLOCM_GLOBAL_LDS=1` (the tests' way
/// to have every kernel's LDS in global memory).
fn block_shared(d: &zlocm_cuda::Driver) -> Result<u32, hipError_t> {
    static ALL_GLOBAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ALL_GLOBAL.get_or_init(|| std::env::var("ZLOCM_GLOBAL_LDS").is_ok_and(|v| v == "1")) {
        return Ok(0);
    }
    let mut most = 0;
    // SAFETY: a plain attribute query of the current device.
    let r = unsafe {
        (d.cuDeviceGetAttribute)(&mut most, zlocm_cuda::attr::MAX_SHARED_MEMORY_PER_BLOCK_OPTIN, ctx::current())
    };
    if r != zlocm_cuda::CUDA_SUCCESS {
        return Err(ctx::hip(r));
    }
    Ok(most.max(0) as u32)
}

/// The current device's `sm_XY`.
fn sm(d: &zlocm_cuda::Driver) -> Result<u32, hipError_t> {
    let (mut major, mut minor) = (0, 0);
    let dev = ctx::current();
    // SAFETY: plain attribute queries of a valid device.
    unsafe {
        (d.cuDeviceGetAttribute)(&mut major, zlocm_cuda::attr::COMPUTE_CAPABILITY_MAJOR, dev);
        (d.cuDeviceGetAttribute)(&mut minor, zlocm_cuda::attr::COMPUTE_CAPABILITY_MINOR, dev);
    }
    Ok((major * 10 + minor) as u32)
}

fn driver_version(d: &zlocm_cuda::Driver) -> i32 {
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
fn compile(d: &zlocm_cuda::Driver, name: &str, ptx: String) -> Result<Vec<u8>, hipError_t> {
    let _one = (ptx.len() > 4 << 20).then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()));
    link(d, name, ptx, &[])
}

/// One compile of large PTX at a time in a process (ptxas takes gigabytes for one).
static LARGE: Mutex<()> = Mutex::new(());

/// The cubin of a kernel given in parts (`Module::parts`): each function's relocatable object, from the cache or
/// made by nvPTXCompiler (and cached: other kernels call the same functions), linked with the kernel's PTX. The
/// objects are made on up to `compile_threads()` threads, those of functions over 4 MB of PTX one at a time.
fn compile_parts(
    d: &zlocm_cuda::Driver,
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
fn link(d: &zlocm_cuda::Driver, name: &str, ptx: String, objects: &[Vec<u8>]) -> Result<Vec<u8>, hipError_t> {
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
        let r = (d.cuLinkCreate_v2)(2, opts.as_mut_ptr(), vals.as_mut_ptr(), &mut state);
        if r != zlocm_cuda::CUDA_SUCCESS {
            return Err(ctx::hip(r));
        }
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
fn load_image(d: &zlocm_cuda::Driver, cubin: &[u8]) -> Result<CUmodule, zlocm_cuda::CUresult> {
    let mut module = std::ptr::null_mut();
    // SAFETY: `cubin` is a whole cubin; no options.
    let r = unsafe {
        (d.cuModuleLoadDataEx)(
            &mut module,
            cubin.as_ptr() as *const c_void,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if r == zlocm_cuda::CUDA_SUCCESS { Ok(module) } else { Err(r) }
}

/// A file-name-safe prefix of a kernel name, made unique by a hash of the whole name.
fn short(name: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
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

/// A `hipFunction_t`: a kernel of a program.
pub struct Function {
    pub program: Arc<Program>,
    pub name: String,
}

/// Addresses of the function handles handed out, which live for the rest of the process.
static FUNCTIONS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

impl Function {
    /// A new function handle.
    pub fn into_handle(self) -> hipFunction_t {
        let p = Box::into_raw(Box::new(self));
        FUNCTIONS.lock().unwrap().push(p as usize);
        p as hipFunction_t
    }

    /// The function of `p`, if it is a function handle.
    pub fn of_handle<'a>(p: *const c_void) -> Option<&'a Function> {
        // SAFETY: a recorded address is a Box of Function that is never freed.
        FUNCTIONS.lock().unwrap().contains(&(p as usize)).then(|| unsafe { &*(p as *const Function) })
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
