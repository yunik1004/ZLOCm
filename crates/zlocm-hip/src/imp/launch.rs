//! Kernel launches and modules: kernels run as their PTX translation (`crate::kernel`).

use super::conv::per_thread;
use crate::imp::ctx::{self, cu, tri};
use crate::kernel::{self, Args, Function, Loaded, Program, dim};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::sync::{Arc, Mutex};
use zlocm_hip_sys::*;

/// The function of a `hipFunction_t`.
fn function<'a>(f: hipFunction_t) -> Result<&'a Function, hipError_t> {
    Function::of_handle(f.cast()).ok_or(hipErrorInvalidResourceHandle)
}

/// The kernel of a `hipFunction_t`, loaded on the current device.
fn module_kernel(f: hipFunction_t) -> Result<Arc<Loaded>, hipError_t> {
    module_kernel_with_cluster(f, None)
}

fn module_kernel_with_cluster(f: hipFunction_t, cluster: Option<[u32; 3]>) -> Result<Arc<Loaded>, hipError_t> {
    let function = function(f)?;
    match crate::callback::targets() {
        Some(targets) => {
            crate::callback::module_kernel_calling(&function.program()?, &function.name, &targets, cluster)
        }
        None => function.program()?.load_with_cluster(&function.name, cluster),
    }
}

pub unsafe fn hipLaunchKernel(
    function_address: *const c_void,
    numBlocks: dim3,
    dimBlocks: dim3,
    args: *mut *mut c_void,
    sharedMemBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    let l = tri!(kernel::loaded(function_address));
    kernel::launch(&l, numBlocks, dimBlocks, sharedMemBytes as u32, stream as _, Args::Pointers(args))
}

pub unsafe fn hipExtLaunchKernel(
    function_address: *const c_void,
    numBlocks: dim3,
    dimBlocks: dim3,
    args: *mut *mut c_void,
    sharedMemBytes: usize,
    stream: hipStream_t,
    startEvent: hipEvent_t,
    stopEvent: hipEvent_t,
    _flags: c_int,
) -> hipError_t {
    with_events(startEvent, stopEvent, stream, || unsafe {
        hipLaunchKernel(function_address, numBlocks, dimBlocks, args, sharedMemBytes, stream)
    })
}

/// `launch` with `start` (when not null) recorded on `stream` before it and `stop` after it.
fn with_events(
    start: hipEvent_t,
    stop: hipEvent_t,
    stream: hipStream_t,
    launch: impl FnOnce() -> hipError_t,
) -> hipError_t {
    let record = |e: hipEvent_t| if e.is_null() { hipSuccess } else { unsafe { super::hipEventRecord(e, stream) } };
    match record(start) {
        hipSuccess => {}
        e => return e,
    }
    match launch() {
        hipSuccess => record(stop),
        e => e,
    }
}

pub unsafe fn hipModuleLoadData(module: Option<&mut hipModule_t>, image: *const c_void) -> hipError_t {
    let Some(module) = module else { return hipErrorInvalidValue };
    if image.is_null() {
        return hipErrorInvalidValue;
    }
    let bytes = tri!(unsafe { kernel::image_at(image as *const u8) });
    let program = tri!(Program::new(bytes));
    let _ = program.source.set(std::sync::Arc::new(bytes.to_vec()));
    *module = program.into_module().cast();
    hipSuccess
}

/// The JIT options are not used, as hip_runtime_api.h documents and AMD's runtime does (hip_module.cpp).
pub unsafe fn hipModuleLoadDataEx(
    module: Option<&mut hipModule_t>,
    image: *const c_void,
    _numOptions: c_uint,
    _options: *mut hipJitOption,
    _optionValues: *mut *mut c_void,
) -> hipError_t {
    unsafe { hipModuleLoadData(module, image) }
}

pub unsafe fn hipModuleLoad(module: Option<&mut hipModule_t>, fname: *const c_char) -> hipError_t {
    let Some(module) = module else { return hipErrorInvalidValue };
    let path = tri!(kernel::c_name(fname));
    let Ok(bytes) = std::fs::read(&path) else { return hipErrorFileNotFound };
    let program = tri!(Program::new(&bytes));
    let _ = program.source.set(std::sync::Arc::new(bytes));
    *module = program.into_module().cast();
    hipSuccess
}

/// Unloads the module: its kernels' device code and image are freed once no launch made before holds them, and its
/// function handles answer `hipErrorInvalidResourceHandle` from then on.
///
/// As CLR's: a null module is `hipErrorInvalidResourceHandle`, then the call is refused during a capture as
/// `capture::supported` says.
pub unsafe fn hipModuleUnload(module: hipModule_t) -> hipError_t {
    if module.is_null() {
        return hipErrorInvalidResourceHandle;
    }
    let _capture = tri!(super::capture::supported());
    tri!(Program::unload(module.cast()));
    hipSuccess
}

pub unsafe fn hipModuleGetFunction(
    function: *mut hipFunction_t,
    module: hipModule_t,
    kname: *const c_char,
) -> hipError_t {
    if function.is_null() {
        return hipErrorInvalidValue;
    }
    let program = tri!(Program::of_module(module.cast()));
    let name = tri!(kernel::c_name(kname));
    if !program.kernels.contains_key(&name) {
        if crate::entry::tracing() {
            eprintln!("zlocm: no kernel {name} in the module");
        }
        return hipErrorNotFound;
    }
    unsafe { *function = Function::handle(&program, name) };
    hipSuccess
}

pub unsafe fn hipModuleLaunchKernel(
    f: hipFunction_t,
    gridDimX: c_uint,
    gridDimY: c_uint,
    gridDimZ: c_uint,
    blockDimX: c_uint,
    blockDimY: c_uint,
    blockDimZ: c_uint,
    sharedMemBytes: c_uint,
    stream: hipStream_t,
    kernelParams: *mut *mut c_void,
    extra: *mut *mut c_void,
) -> hipError_t {
    let l = tri!(module_kernel(f));
    let (grid, block) = (dim(gridDimX, gridDimY, gridDimZ), dim(blockDimX, blockDimY, blockDimZ));
    kernel::launch(&l, grid, block, sharedMemBytes, stream as _, Args::new(kernelParams, extra))
}

/// `hipModuleLaunchKernel` with sizes in work-items, as OpenCL counts them, and events recorded around the launch,
/// as CLR's `ihipModuleLaunchKernel`: a workgroup larger than the grid is cut to it, and a grid size that is not a
/// multiple of the workgroup's ends in a partial workgroup, refused (`hipErrorInvalidValue`) for a kernel compiled
/// for uniform workgroups (hipcc's default). `hipExtAnyOrderLaunch` lets the launch start before earlier work on the
/// stream ends, which in-order execution satisfies.
/// A flag of zlocm's own for `hipExtModuleLaunchKernel`, which zlocm's HSA runtime sets: an AQL dispatch packet's
/// launch, which ROCr runs with partial workgroups whatever the kernel's uniform-workgroup attribute (CLR's check of
/// it is CLR's, not the packet processor's).
pub const DISPATCH_PACKET: u32 = 1 << 31;

#[derive(Clone, Copy)]
struct AqlPacket {
    extra: *mut *mut c_void,
    bytes: [u8; zlocm_ptx::PACKET_BYTES],
}

thread_local! {
    static AQL_PACKET: Cell<Option<AqlPacket>> = const { Cell::new(None) };
}

/// Keeps the ordinary AQL packet available through the public HIP launch and its tracing wrappers.
struct AqlPacketScope(Option<AqlPacket>);

impl Drop for AqlPacketScope {
    fn drop(&mut self) {
        AQL_PACKET.set(self.0);
    }
}

pub unsafe fn hipExtModuleLaunchKernel(
    f: hipFunction_t,
    globalWorkSizeX: u32,
    globalWorkSizeY: u32,
    globalWorkSizeZ: u32,
    localWorkSizeX: u32,
    localWorkSizeY: u32,
    localWorkSizeZ: u32,
    sharedMemBytes: usize,
    hStream: hipStream_t,
    kernelParams: *mut *mut c_void,
    extra: *mut *mut c_void,
    startEvent: hipEvent_t,
    stopEvent: hipEvent_t,
    flags: u32,
) -> hipError_t {
    let l = tri!(module_kernel(f));
    if !kernelParams.is_null() && !extra.is_null() {
        return hipErrorInvalidValue;
    }
    let global = [globalWorkSizeX, globalWorkSizeY, globalWorkSizeZ];
    let mut local = [localWorkSizeX, localWorkSizeY, localWorkSizeZ];
    if global.contains(&0) || local.contains(&0) {
        return hipErrorInvalidConfiguration;
    }
    for (l, g) in local.iter_mut().zip(global) {
        *l = (*l).min(g);
    }
    if l.kernel.uniform_work_group_size
        && flags & DISPATCH_PACKET == 0
        && global.iter().zip(local).any(|(g, l)| g % l != 0)
    {
        return hipErrorInvalidValue;
    }
    let Ok(shared) = c_uint::try_from(sharedMemBytes) else { return hipErrorInvalidValue };
    let block = dim(local[0], local[1], local[2]);
    let packet =
        if flags & DISPATCH_PACKET != 0 { AQL_PACKET.get().filter(|packet| packet.extra == extra) } else { None };
    with_events(startEvent, stopEvent, hStream, || {
        kernel::launch_global(
            &l,
            global,
            block,
            shared,
            hStream as _,
            Args::new(kernelParams, extra),
            packet.as_ref().map(|packet| &packet.bytes),
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn launch_aql(
    f: hipFunction_t,
    global: [u32; 3],
    mut block: [u32; 3],
    cluster: Option<[u32; 3]>,
    packet: &[u8; zlocm_ptx::PACKET_BYTES],
    shared: u32,
    stream: hipStream_t,
    extra: *mut *mut c_void,
    start: hipEvent_t,
    stop: hipEvent_t,
    prefetch: Option<&crate::prefetch::Config>,
) -> hipError_t {
    if cluster.is_none() && prefetch.is_none() {
        let _scope = AqlPacketScope(AQL_PACKET.replace(Some(AqlPacket { extra, bytes: *packet })));
        let [gx, gy, gz] = global;
        let [bx, by, bz] = block;
        // SAFETY: the AQL bridge's caller supplies these live HIP launch arguments and events.
        return unsafe {
            crate::hipExtModuleLaunchKernel(
                f,
                gx,
                gy,
                gz,
                bx,
                by,
                bz,
                shared as usize,
                stream,
                std::ptr::null_mut(),
                extra,
                start,
                stop,
                DISPATCH_PACKET,
            )
        };
    }
    if ctx::profile().family != zlocm_isa::Family::Gfx12 {
        return hipErrorNotSupported;
    }
    if cluster.is_none() {
        for (local, global) in block.iter_mut().zip(global) {
            *local = (*local).min(global);
        }
    }
    let loaded = tri!(module_kernel_with_cluster(f, cluster));
    let [x, y, z] = block;
    let sizes = kernel::Sizes::global(global, dim(x, y, z));
    let mut launch = tri!(kernel::prepare_sized(&loaded, sizes, shared, Args::Extra(extra), 0));
    launch.aql_packet(packet);
    with_events(start, stop, stream, || launch.launch_with_prefetch(stream.cast(), false, prefetch))
}

/// The same as `hipExtModuleLaunchKernel`.
pub unsafe fn hipHccModuleLaunchKernel(
    f: hipFunction_t,
    globalWorkSizeX: u32,
    globalWorkSizeY: u32,
    globalWorkSizeZ: u32,
    localWorkSizeX: u32,
    localWorkSizeY: u32,
    localWorkSizeZ: u32,
    sharedMemBytes: usize,
    hStream: hipStream_t,
    kernelParams: *mut *mut c_void,
    extra: *mut *mut c_void,
    startEvent: hipEvent_t,
    stopEvent: hipEvent_t,
) -> hipError_t {
    unsafe {
        hipExtModuleLaunchKernel(
            f,
            globalWorkSizeX,
            globalWorkSizeY,
            globalWorkSizeZ,
            localWorkSizeX,
            localWorkSizeY,
            localWorkSizeZ,
            sharedMemBytes,
            hStream,
            kernelParams,
            extra,
            startEvent,
            stopEvent,
            0,
        )
    }
}

/// What HIP reports of a kernel before (or without) running it, as CLR's `DeviceFunc::getAttributes`: the
/// architecture's version, its VGPRs, its LDS and the most dynamic LDS it may take (the device's LDS less its own,
/// unless `hipFuncSetAttribute` set it), `constSizeBytes` CLR's 0 - 1.
fn attributes(program: &Arc<Program>, name: &str, device: c_int) -> Result<hipFuncAttributes, hipError_t> {
    let k = program.kernels.get(name).ok_or(hipErrorInvalidDeviceFunction)?;
    let max_dynamic = (ctx::profile().lds_per_workgroup - k.group_segment_fixed_size) as c_int;
    let set = MAX_DYNAMIC_LDS.lock().unwrap().get(&(Arc::as_ptr(program) as usize, name.to_string(), device)).copied();
    Ok(hipFuncAttributes {
        binaryVersion: 95,
        ptxVersion: 95,
        constSizeBytes: usize::MAX,
        maxThreadsPerBlock: kernel::max_threads(k) as c_int,
        sharedSizeBytes: k.group_segment_fixed_size as usize,
        localSizeBytes: k.private_segment_fixed_size as usize,
        maxDynamicSharedSizeBytes: set.unwrap_or(max_dynamic),
        numRegs: k.vgpr_count as c_int,
        ..Default::default()
    })
}

/// `hipFuncAttributeMaxDynamicSharedMemorySize` set by `hipFuncSetAttribute`, by program, kernel and device (CLR
/// keeps it in the device kernel's work-group information).
static MAX_DYNAMIC_LDS: Mutex<std::collections::BTreeMap<(usize, String, c_int), c_int>> =
    Mutex::new(std::collections::BTreeMap::new());

pub unsafe fn hipFuncGetAttributes(attr: Option<&mut hipFuncAttributes>, func: *const c_void) -> hipError_t {
    let Some(attr) = attr else { return hipErrorInvalidValue };
    let (program, name) = tri!(kernel::kernel_of(func));
    *attr = tri!(attributes(&program, &name, ctx::current()));
    hipSuccess
}

/// As CLR's: the most dynamic LDS (from 0 to the device's LDS less the kernel's own) is kept and reported; a
/// carveout must be from -1 to 100 and changes nothing (as in CLR); other attributes are accepted.
pub unsafe fn hipFuncSetAttribute(func: *const c_void, attr: hipFuncAttribute, value: c_int) -> hipError_t {
    if func.is_null() {
        return hipErrorInvalidDeviceFunction;
    }
    if attr > hipFuncAttributeMax {
        return hipErrorInvalidValue;
    }
    let (program, name) = tri!(kernel::kernel_of(func));
    set_kernel_attribute(&program, &name, attr, value, ctx::current())
}

pub(super) fn set_kernel_attribute(
    program: &Arc<Program>,
    name: &str,
    attr: hipFuncAttribute,
    value: c_int,
    device: c_int,
) -> hipError_t {
    if attr > hipFuncAttributeMax {
        return hipErrorInvalidValue;
    }
    let k = tri!(program.kernels.get(name).ok_or(hipErrorInvalidDeviceFunction));
    if attr == hipFuncAttributeMaxDynamicSharedMemorySize {
        let available = (ctx::profile().lds_per_workgroup - k.group_segment_fixed_size) as c_int;
        if !(0..=available).contains(&value) {
            return hipErrorInvalidValue;
        }
        MAX_DYNAMIC_LDS.lock().unwrap().insert((Arc::as_ptr(program) as usize, name.to_string(), device), value);
    }
    if attr == hipFuncAttributePreferredSharedMemoryCarveout && !(-1..=100).contains(&value) {
        return hipErrorInvalidValue;
    }
    hipSuccess
}

/// As CLR's: one of HIP's four cache configurations, which change nothing.
pub unsafe fn hipFuncSetCacheConfig(func: *const c_void, config: hipFuncCache_t) -> hipError_t {
    if func.is_null() {
        return hipErrorInvalidDeviceFunction;
    }
    if config > hipFuncCachePreferEqual {
        return hipErrorInvalidValue;
    }
    hipSuccess
}

pub unsafe fn hipModuleGetGlobal(
    dptr: *mut hipDeviceptr_t,
    bytes: *mut usize,
    hmod: hipModule_t,
    name: *const c_char,
) -> hipError_t {
    let program = tri!(Program::of_module(hmod.cast()));
    let name = tri!(kernel::c_name(name));
    let (addr, size) = tri!(program.global(&name));
    if !dptr.is_null() {
        unsafe { *dptr = addr as hipDeviceptr_t };
    }
    if !bytes.is_null() {
        unsafe { *bytes = size };
    }
    hipSuccess
}

pub unsafe fn hipGetSymbolAddress(devPtr: Option<&mut *mut c_void>, symbol: *const c_void) -> hipError_t {
    let Some(devPtr) = devPtr else { return hipErrorInvalidValue };
    let (addr, _) = tri!(kernel::symbol(symbol));
    *devPtr = addr as *mut c_void;
    hipSuccess
}

pub unsafe fn hipGetSymbolSize(size: Option<&mut usize>, symbol: *const c_void) -> hipError_t {
    let Some(size) = size else { return hipErrorInvalidValue };
    let (_, n) = tri!(kernel::symbol(symbol));
    *size = n;
    hipSuccess
}

pub unsafe fn hipMemcpyToSymbol(
    symbol: *const c_void,
    src: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    tri!(super::capture::capturing());
    let dst = tri!(kernel::symbol_range(symbol, offset, sizeBytes));
    unsafe { crate::imp::hipMemcpy(dst, src, sizeBytes, kind) }
}

pub unsafe fn hipMemcpyFromSymbol(
    dst: *mut c_void,
    symbol: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    tri!(super::capture::capturing());
    let src = tri!(kernel::symbol_range(symbol, offset, sizeBytes));
    let r = unsafe { crate::imp::hipMemcpy(dst, src, sizeBytes, kind) };
    // A function pointer read to the host while the thread names its callbacks (`callback::note_read`).
    if r == hipSuccess && sizeBytes == 8 && kind == hipMemcpyDeviceToHost && !dst.is_null() {
        // SAFETY: the copy just wrote 8 bytes there.
        crate::callback::note_read(unsafe { dst.cast::<u64>().read_unaligned() });
    }
    r
}

pub unsafe fn hipMemcpyToSymbolAsync(
    symbol: *const c_void,
    src: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let dst = tri!(kernel::symbol_range(symbol, offset, sizeBytes));
    unsafe { crate::imp::hipMemcpyAsync(dst, src, sizeBytes, kind, stream) }
}

pub unsafe fn hipMemcpyFromSymbolAsync(
    dst: *mut c_void,
    symbol: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let src = tri!(kernel::symbol_range(symbol, offset, sizeBytes));
    unsafe { crate::imp::hipMemcpyAsync(dst, src, sizeBytes, kind, stream) }
}

fn potential_block_size(
    l: Result<Arc<kernel::Loaded>, hipError_t>,
    grid: *mut c_int,
    block: *mut c_int,
    dynamic: usize,
    limit: c_int,
) -> hipError_t {
    if grid.is_null() || block.is_null() {
        return hipErrorInvalidValue;
    }
    let (g, b) = tri!(tri!(l).potential_block_size(dynamic, limit));
    unsafe { (*grid, *block) = (g, b) };
    hipSuccess
}

fn active_blocks(
    l: Result<Arc<kernel::Loaded>, hipError_t>,
    n: *mut c_int,
    block: c_int,
    dynamic: usize,
) -> hipError_t {
    if n.is_null() || block <= 0 {
        return hipErrorInvalidValue;
    }
    let v = tri!(tri!(l).active_blocks(block as u32, dynamic));
    unsafe { *n = v };
    hipSuccess
}

pub unsafe fn hipOccupancyMaxPotentialBlockSize(
    gridSize: *mut c_int,
    blockSize: *mut c_int,
    f: *const c_void,
    dynSharedMemPerBlk: usize,
    blockSizeLimit: c_int,
) -> hipError_t {
    potential_block_size(kernel::loaded(f), gridSize, blockSize, dynSharedMemPerBlk, blockSizeLimit)
}

pub unsafe fn hipModuleOccupancyMaxPotentialBlockSize(
    gridSize: *mut c_int,
    blockSize: *mut c_int,
    f: hipFunction_t,
    dynSharedMemPerBlk: usize,
    blockSizeLimit: c_int,
) -> hipError_t {
    potential_block_size(module_kernel(f), gridSize, blockSize, dynSharedMemPerBlk, blockSizeLimit)
}

pub unsafe fn hipModuleOccupancyMaxPotentialBlockSizeWithFlags(
    gridSize: *mut c_int,
    blockSize: *mut c_int,
    f: hipFunction_t,
    dynSharedMemPerBlk: usize,
    blockSizeLimit: c_int,
    _flags: c_uint,
) -> hipError_t {
    potential_block_size(module_kernel(f), gridSize, blockSize, dynSharedMemPerBlk, blockSizeLimit)
}

pub unsafe fn hipOccupancyMaxActiveBlocksPerMultiprocessor(
    numBlocks: *mut c_int,
    f: *const c_void,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
) -> hipError_t {
    active_blocks(kernel::loaded(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

pub unsafe fn hipOccupancyMaxActiveBlocksPerMultiprocessorWithFlags(
    numBlocks: *mut c_int,
    f: *const c_void,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
    _flags: c_uint,
) -> hipError_t {
    active_blocks(kernel::loaded(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

pub unsafe fn hipModuleOccupancyMaxActiveBlocksPerMultiprocessor(
    numBlocks: *mut c_int,
    f: hipFunction_t,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
) -> hipError_t {
    active_blocks(module_kernel(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

pub unsafe fn hipModuleOccupancyMaxActiveBlocksPerMultiprocessorWithFlags(
    numBlocks: *mut c_int,
    f: hipFunction_t,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
    _flags: c_uint,
) -> hipError_t {
    active_blocks(module_kernel(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

/// A grid of a multi-device cooperative launch (the rest of ockl's `mg_info`): the multi-grid barrier all its
/// grids share, its rank, how many grids there are, and the work-items of the grids before it and of all.
struct MultiGrid {
    mgs: u64,
    grid_id: u32,
    num_grids: u32,
    prev_sum: u64,
    all_sum: u64,
}

/// A cooperative launch: CUDA guarantees every workgroup is resident at once, and grid-wide synchronization
/// (`__ockl_grid_sync`, `__ockl_multi_grid_sync`) reads ockl's `mg_info` through `hidden_multigrid_sync_arg`, as
/// CLR fills it: the multi-grid barrier and the grid's place among the grids (zero for a single grid), the
/// grid's barrier zeroed and its workgroup count. It is written on the stream into the next of the device's
/// sync slots (CLR takes it from its kernel argument ring), so a launch allocates nothing.
fn launch_cooperative(
    l: &Arc<kernel::Loaded>,
    grid: dim3,
    block: dim3,
    shared: u32,
    stream: hipStream_t,
    args: Args,
    multi: Option<&MultiGrid>,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let s: zlocm_cuda::CUstream = stream.cast();
    let mut sync = 0;
    if kernel::wants_grid_sync(l) {
        let groups = grid.x.saturating_mul(grid.y).saturating_mul(grid.z);
        sync = tri!(sync_slot(d));
        let m = multi.unwrap_or(&MultiGrid { mgs: 0, grid_id: 0, num_grids: 0, prev_sum: 0, all_sum: 0 });
        let words = [
            (0, m.mgs as u32),
            (4, (m.mgs >> 32) as u32),
            (8, m.grid_id),
            (12, m.num_grids),
            (16, m.prev_sum as u32),
            (20, (m.prev_sum >> 32) as u32),
            (24, m.all_sum as u32),
            (28, (m.all_sum >> 32) as u32),
            (40, groups),
        ];
        // Fills, not a copy from the host: those wait for the stream's work before returning.
        cu!((d.cuMemsetD8Async)(sync, 0, SYNC_SLOT as usize, s));
        for (at, v) in words.into_iter().filter(|&(_, v)| v != 0) {
            cu!((d.cuMemsetD32Async)(sync + at, v, 1, s));
        }
    }
    match kernel::prepare(l, grid, block, shared, args, sync) {
        Ok(mut p) => p.launch(s, true),
        Err(e) => e,
    }
}

/// Bytes of a sync slot (ockl's `mg_info`, 48 bytes, aligned to 64) and the slots of a device.
const SYNC_SLOT: u64 = 64;
const SYNC_SLOTS: u64 = 1024;

/// The current device's next sync slot. The slots are made at its first cooperative launch and taken in turn;
/// a slot comes round again only after 1023 other cooperative launches, which cannot all still be running.
fn sync_slot(d: &'static zlocm_cuda::Driver) -> Result<u64, hipError_t> {
    static SLOTS: Mutex<Vec<(c_int, u64, u64)>> = Mutex::new(Vec::new());
    let device = ctx::current();
    let mut all = SLOTS.lock().unwrap();
    if !all.iter().any(|(dev, _, _)| *dev == device) {
        let _relaxed = ctx::RelaxedCapture::new(d);
        let mut at = 0;
        ctx::check(unsafe { (d.cuMemAlloc_v2)(&mut at, (SYNC_SLOT * SYNC_SLOTS) as usize) })?;
        all.push((device, at, 0));
    }
    let slot = all.iter_mut().find(|(dev, _, _)| *dev == device).unwrap();
    let at = slot.1 + SYNC_SLOT * (slot.2 % SYNC_SLOTS);
    slot.2 += 1;
    Ok(at)
}

/// The multi-grid barrier (ockl's `mg_sync`) of launches whose first grid is on `device`, as CLR keeps one per
/// first device: in pinned host memory every device reaches, zeroed once (its count returns to zero after each
/// barrier).
fn multi_grid_barrier(device: c_int) -> Result<u64, hipError_t> {
    static BARRIERS: Mutex<u64> = Mutex::new(0);
    let d = ctx::bind()?;
    let mut base = BARRIERS.lock().unwrap();
    if *base == 0 {
        let n = ctx::device_count().max(1) as usize;
        let mut host = std::ptr::null_mut();
        // Portable and mapped: at the same address on every device.
        ctx::check(unsafe { (d.cuMemHostAlloc)(&mut host, 64 * n, 0x1 | 0x2) })?;
        // SAFETY: fresh host memory of that size.
        unsafe { std::ptr::write_bytes(host as *mut u8, 0, 64 * n) };
        let mut dev = 0;
        ctx::check(unsafe { (d.cuMemHostGetDevicePointer_v2)(&mut dev, host, 0) })?;
        *base = dev;
    }
    Ok(*base + 64 * device as u64)
}

pub unsafe fn hipLaunchCooperativeKernel(
    f: *const c_void,
    gridDim: dim3,
    blockDimX: dim3,
    kernelParams: *mut *mut c_void,
    sharedMemBytes: c_uint,
    stream: hipStream_t,
) -> hipError_t {
    let l = tri!(kernel::loaded(f));
    launch_cooperative(&l, gridDim, blockDimX, sharedMemBytes, stream, Args::Pointers(kernelParams), None)
}

pub unsafe fn hipLaunchCooperativeKernel_spt(
    f: *const c_void,
    gridDim: dim3,
    blockDim: dim3,
    kernelParams: *mut *mut c_void,
    sharedMemBytes: u32,
    hStream: hipStream_t,
) -> hipError_t {
    unsafe {
        hipLaunchCooperativeKernel(f, gridDim, blockDim, kernelParams, sharedMemBytes, per_thread(hStream).cast())
    }
}

pub unsafe fn hipModuleLaunchCooperativeKernel(
    f: hipFunction_t,
    gridDimX: c_uint,
    gridDimY: c_uint,
    gridDimZ: c_uint,
    blockDimX: c_uint,
    blockDimY: c_uint,
    blockDimZ: c_uint,
    sharedMemBytes: c_uint,
    stream: hipStream_t,
    kernelParams: *mut *mut c_void,
) -> hipError_t {
    let l = tri!(module_kernel(f));
    let (grid, block) = (dim(gridDimX, gridDimY, gridDimZ), dim(blockDimX, blockDimY, blockDimZ));
    launch_cooperative(&l, grid, block, sharedMemBytes, stream, Args::Pointers(kernelParams), None)
}

/// One grid of a multi-device launch.
struct DeviceLaunch {
    function: Result<Arc<Loaded>, hipError_t>,
    grid: dim3,
    block: dim3,
    shared: c_uint,
    stream: hipStream_t,
    args: *mut *mut c_void,
}

/// The device of `stream`.
fn stream_device(stream: hipStream_t) -> Result<c_int, hipError_t> {
    let mut device = ctx::current();
    // SAFETY: a stream of the caller's.
    match unsafe { super::hipStreamGetDevice(stream, Some(&mut device)) } {
        hipSuccess => Ok(device),
        e => Err(e),
    }
}

/// Waits for the work on each of `streams` (CLR's `hip::Stream::finish`).
fn finish(streams: &[(hipStream_t, c_int)]) -> Result<(), hipError_t> {
    for &(s, device) in streams {
        ctx::set_current(device)?;
        let d = ctx::bind()?;
        ctx::check(unsafe { (d.cuStreamSynchronize)(s.cast()) })?;
    }
    Ok(())
}

/// Launches one grid on each device, as CLR's `ihipModuleLaunchCooperativeKernelMultiDevice`: grid `k` on device
/// `k` (its stream's), all with the same grid, workgroup and LDS sizes; unless `flags` has
/// `hipCooperativeLaunchMultiDeviceNoPreSync`, after the work on all the streams has ended, and unless it has
/// `hipCooperativeLaunchMultiDeviceNoPostSync`, returning once the launches have ended. Cooperative launches share
/// a multi-grid barrier; with `cooperative` false they are independent (`hipExtLaunchMultiKernelMultiDevice`).
fn launch_multi(list: &[DeviceLaunch], flags: c_uint, cooperative: bool) -> hipError_t {
    let n = list.len();
    if n == 0 || n > ctx::device_count() as usize {
        return hipErrorInvalidValue;
    }
    if flags > hipCooperativeLaunchMultiDeviceNoPostSync + hipCooperativeLaunchMultiDeviceNoPreSync {
        return hipErrorInvalidValue;
    }
    let items = |p: &DeviceLaunch| {
        let b = p.block.x as u64 * p.block.y as u64 * p.block.z as u64;
        (p.grid.x as u64 * p.grid.y as u64 * p.grid.z as u64 * b, b)
    };
    let mut streams = Vec::with_capacity(n);
    for p in list {
        if items(p).1 == 0 {
            return hipErrorInvalidConfiguration;
        }
        if p.stream.is_null() {
            return hipErrorInvalidResourceHandle;
        }
        let device = tri!(stream_device(p.stream));
        if streams.iter().any(|&(_, d)| d == device) {
            return hipErrorInvalidDevice;
        }
        streams.push((p.stream, device));
    }
    let all_sum: u64 = list.iter().map(|p| items(p).0).sum();
    let saved = ctx::current();
    let run = || -> Result<(), hipError_t> {
        if flags & hipCooperativeLaunchMultiDeviceNoPreSync == 0 {
            finish(&streams)?;
        }
        for w in list.windows(2) {
            let same = |a: dim3, b: dim3| (a.x, a.y, a.z) == (b.x, b.y, b.z);
            if !same(w[0].grid, w[1].grid) || !same(w[0].block, w[1].block) || w[0].shared != w[1].shared {
                return Err(hipErrorInvalidValue);
            }
        }
        let mgs = if cooperative { multi_grid_barrier(streams[0].1)? } else { 0 };
        let mut prev_sum = 0;
        for (k, p) in list.iter().enumerate() {
            // CLR launches grid k on device k.
            if streams[k].1 != k as c_int {
                return Err(hipErrorInvalidResourceHandle);
            }
            ctx::set_current(streams[k].1)?;
            let l = p.function.clone()?;
            let args = Args::Pointers(p.args);
            let r = if cooperative {
                let m = MultiGrid { mgs, grid_id: k as u32, num_grids: n as u32, prev_sum, all_sum };
                launch_cooperative(&l, p.grid, p.block, p.shared, p.stream, args, Some(&m))
            } else {
                kernel::launch(&l, p.grid, p.block, p.shared, p.stream.cast(), args)
            };
            if r != hipSuccess {
                return Err(r);
            }
            prev_sum += items(p).0;
        }
        if flags & hipCooperativeLaunchMultiDeviceNoPostSync == 0 {
            finish(&streams)?;
        }
        Ok(())
    };
    let r = run();
    let _ = ctx::set_current(saved);
    r.err().unwrap_or(hipSuccess)
}

pub unsafe fn hipModuleLaunchCooperativeKernelMultiDevice(
    launchParamsList: *mut hipFunctionLaunchParams,
    numDevices: c_uint,
    flags: c_uint,
) -> hipError_t {
    let list = tri!(unsafe { launch_list(launchParamsList, numDevices as usize) });
    let launches: Vec<_> = list
        .iter()
        .map(|p| DeviceLaunch {
            function: stream_device(p.hStream).and_then(|device| {
                let saved = ctx::current();
                ctx::set_current(device)?;
                let l = module_kernel(p.function);
                ctx::set_current(saved)?;
                l
            }),
            grid: dim(p.gridDimX, p.gridDimY, p.gridDimZ),
            block: dim(p.blockDimX, p.blockDimY, p.blockDimZ),
            shared: p.sharedMemBytes,
            stream: p.hStream,
            args: p.kernelParams,
        })
        .collect();
    launch_multi(&launches, flags, true)
}

/// The `n` launch parameters at `list`.
unsafe fn launch_list<'a, T>(list: *mut T, n: usize) -> Result<&'a [T], hipError_t> {
    if list.is_null() {
        return Err(hipErrorInvalidValue);
    }
    // SAFETY: the caller's list holds `n` entries.
    Ok(unsafe { std::slice::from_raw_parts(list, n) })
}

/// Launches of a host function on several devices, as CLR's `ihipLaunchCooperativeKernelMultiDevice`: each on its
/// stream (not the null or legacy stream, not one capturing), all the same function.
unsafe fn launch_each(list: *mut hipLaunchParams, n: c_int, flags: c_uint, cooperative: bool) -> hipError_t {
    let list = tri!(unsafe { launch_list(list, n.max(0) as usize) });
    if n > ctx::device_count() {
        return hipErrorInvalidDevice;
    }
    let mut launches = Vec::with_capacity(list.len());
    for (k, p) in list.iter().enumerate() {
        if p.stream.is_null() || p.stream as usize == 1 {
            return hipErrorInvalidResourceHandle;
        }
        let mut status = hipStreamCaptureStatusNone;
        // SAFETY: a stream of the caller's.
        tri!(match unsafe { super::hipStreamIsCapturing(p.stream, &mut status) } {
            hipSuccess => Ok(()),
            _ => Err(hipErrorInvalidValue),
        });
        if status == hipStreamCaptureStatusActive {
            return hipErrorStreamCaptureUnsupported;
        }
        if status == hipStreamCaptureStatusInvalidated {
            return hipErrorStreamCaptureInvalidated;
        }
        let device = tri!(stream_device(p.stream));
        let saved = ctx::current();
        tri!(ctx::set_current(device));
        let l = kernel::loaded(p.func).map_err(|_| hipErrorInvalidDeviceFunction);
        tri!(ctx::set_current(saved));
        let l = tri!(l);
        if k > 0 && p.func != list[k - 1].func {
            return hipErrorInvalidValue;
        }
        launches.push(DeviceLaunch {
            function: Ok(l),
            grid: p.gridDim,
            block: p.blockDim,
            shared: p.sharedMem as c_uint,
            stream: p.stream,
            args: p.args,
        });
    }
    launch_multi(&launches, flags, cooperative)
}

pub unsafe fn hipLaunchCooperativeKernelMultiDevice(
    launchParamsList: *mut hipLaunchParams,
    numDevices: c_int,
    flags: c_uint,
) -> hipError_t {
    unsafe { launch_each(launchParamsList, numDevices, flags, true) }
}

/// As `hipLaunchCooperativeKernelMultiDevice` with independent launches (CLR runs both through
/// `ihipLaunchCooperativeKernelMultiDevice`, the same checks and synchronization).
pub unsafe fn hipExtLaunchMultiKernelMultiDevice(
    launchParamsList: *mut hipLaunchParams,
    numDevices: c_int,
    flags: c_uint,
) -> hipError_t {
    unsafe { launch_each(launchParamsList, numDevices, flags, false) }
}

pub unsafe fn hipLaunchKernel_spt(
    function_address: *const c_void,
    numBlocks: dim3,
    dimBlocks: dim3,
    args: *mut *mut c_void,
    sharedMemBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipLaunchKernel(function_address, numBlocks, dimBlocks, args, sharedMemBytes, per_thread(stream).cast()) }
}

#[derive(Default)]
struct LaunchAttributes {
    cooperative: bool,
    cluster: Option<[u32; 3]>,
    prefetch: Option<crate::prefetch::Config>,
    packed_args: bool,
}

/// Reads the attributes shared by the two extended launch APIs.
fn attribute_launch(
    attrs: *const hipLaunchAttribute,
    n: c_uint,
    check_cluster_on_read: bool,
    driver_stream: Option<hipStream_t>,
) -> Result<LaunchAttributes, hipError_t> {
    if n == 0 {
        return Ok(LaunchAttributes::default());
    }
    if attrs.is_null() {
        return Err(hipErrorInvalidValue);
    }
    // SAFETY: the caller's config holds `n` attributes.
    let attrs = unsafe { std::slice::from_raw_parts(attrs, n as usize) };
    // ROCm 7.14's hipLaunchAttributeClusterDimension stores three unsigned dimensions in the union.
    const CLUSTER_DIMENSION: hipLaunchAttributeID = 4;
    // ROCm 7.2.4 looks for an enabled cooperative attribute and otherwise reports invalid configuration.
    let prefetch = attrs.iter().any(|a| a.id == crate::prefetch::LAUNCH_ATTRIBUTE);
    let extended = prefetch || attrs.iter().any(|a| a.id == CLUSTER_DIMENSION);
    let capturing = if let Some(stream) = driver_stream.filter(|_| prefetch) {
        let d = ctx::bind()?;
        let mut s = hipStreamCaptureStatusNone;
        // SAFETY: CUDA reports a status to this live out-pointer for the driver's launch stream.
        ctx::check(unsafe { (d.cuStreamIsCapturing)(stream.cast(), &mut s) })?;
        (s == hipStreamCaptureStatusActive).then_some(stream)
    } else {
        None
    };
    let mut cluster = None;
    let mut prefetch = None;
    for a in attrs {
        match a.id {
            CLUSTER_DIMENSION => {
                // SAFETY: this attribute's value starts with its three initialized u32 dimensions.
                let requested = unsafe { *(&raw const a.__bindgen_anon_1).cast::<[u32; 3]>() };
                if (check_cluster_on_read || capturing.is_some()) && requested.contains(&0) {
                    return Err(hipErrorInvalidConfiguration);
                }
                cluster = Some(requested);
            }
            hipLaunchAttributeCooperative => {
                // SAFETY: this attribute uses the union's cooperative int.
                if capturing.is_none() && unsafe { *(&raw const a.__bindgen_anon_1).cast::<c_int>() } != 0 {
                    // CLR immediately uses the ordinary cooperative API, which reads the kernel's own geometry.
                    return Ok(LaunchAttributes { cooperative: true, ..Default::default() });
                }
            }
            crate::prefetch::LAUNCH_ATTRIBUTE => {
                // SAFETY: the caller initialized this prefetch attribute's pointer.
                let pointer = unsafe { crate::prefetch::pointer(a) };
                if pointer.is_null() {
                    return Err(hipErrorInvalidValue);
                }
                if let Some(stream) = capturing {
                    super::capture::invalidate(&[stream as usize]);
                    return Err(hipErrorStreamCaptureUnsupported);
                }
                // SAFETY: the caller provides the configuration selected by this launch attribute.
                prefetch = Some(unsafe { crate::prefetch::config(pointer) }?);
            }
            id => {
                crate::entry::warn_once(&format!("launch attribute {id} not supported"));
                if extended {
                    return Err(hipErrorInvalidValue);
                }
            }
        }
    }
    if !extended || cluster.is_some_and(|shape| shape.contains(&0)) {
        return Err(hipErrorInvalidConfiguration);
    }
    Ok(LaunchAttributes { cooperative: false, cluster, prefetch, packed_args: true })
}

pub unsafe fn hipLaunchKernelExC(
    config: Option<&hipLaunchConfig_t>,
    fPtr: *const c_void,
    args: *mut *mut c_void,
) -> hipError_t {
    if fPtr.is_null() {
        return hipErrorInvalidDeviceFunction;
    }
    let Some(c) = config else { return hipErrorInvalidConfiguration };
    let attributes = tri!(attribute_launch(c.attrs, c.numAttrs, true, None));
    let (program, name) = tri!(kernel::kernel_of(fPtr));
    let l = tri!(program.load_with_cluster(&name, attributes.cluster));
    let shared = c.dynamicSmemBytes as u32;
    if attributes.cooperative {
        launch_cooperative(&l, c.gridDim, c.blockDim, shared, c.stream, Args::Pointers(args), None)
    } else {
        kernel::launch_configured(
            &l,
            c.gridDim,
            c.blockDim,
            shared,
            c.stream as _,
            Args::Pointers(args),
            attributes.prefetch.as_ref(),
        )
    }
}

/// The extended non-cooperative path accepts either a parameter array or a packed argument buffer.
pub unsafe fn hipDrvLaunchKernelEx(
    config: Option<&HIP_LAUNCH_CONFIG>,
    f: hipFunction_t,
    params: *mut *mut c_void,
    extra: *mut *mut c_void,
) -> hipError_t {
    if f.is_null() {
        return hipErrorInvalidResourceHandle;
    }
    let Some(c) = config else { return hipErrorInvalidValue };
    let (grid, block) = (dim(c.gridDimX, c.gridDimY, c.gridDimZ), dim(c.blockDimX, c.blockDimY, c.blockDimZ));
    let attributes = tri!(attribute_launch(c.attrs, c.numAttrs, false, Some(c.hStream)));
    let l = tri!(module_kernel_with_cluster(f, attributes.cluster));
    if attributes.cooperative {
        launch_cooperative(&l, grid, block, c.sharedMemBytes, c.hStream, Args::Pointers(params), None)
    } else {
        let args = if attributes.packed_args {
            if !params.is_null() && !extra.is_null() {
                return hipErrorInvalidValue;
            }
            Args::new(params, extra)
        } else {
            Args::Pointers(params)
        };
        kernel::launch_configured(&l, grid, block, c.sharedMemBytes, c.hStream as _, args, attributes.prefetch.as_ref())
    }
}

pub unsafe fn hipFuncGetAttribute(
    value: Option<&mut c_int>,
    attrib: hipFunction_attribute,
    hfunc: hipFunction_t,
) -> hipError_t {
    kernel_attribute(value, attrib, hfunc, ctx::current())
}

pub(super) fn kernel_attribute(
    value: Option<&mut c_int>,
    attrib: hipFunction_attribute,
    hfunc: hipFunction_t,
    device: c_int,
) -> hipError_t {
    let Some(value) = value else { return hipErrorInvalidValue };
    let func = tri!(function(hfunc));
    let program = tri!(func.program());
    let a = tri!(attributes(&program, &func.name, device));
    let v = match attrib {
        HIP_FUNC_ATTRIBUTE_MAX_THREADS_PER_BLOCK => a.maxThreadsPerBlock,
        HIP_FUNC_ATTRIBUTE_SHARED_SIZE_BYTES => a.sharedSizeBytes as c_int,
        HIP_FUNC_ATTRIBUTE_CONST_SIZE_BYTES => a.constSizeBytes as c_int,
        HIP_FUNC_ATTRIBUTE_LOCAL_SIZE_BYTES => a.localSizeBytes as c_int,
        HIP_FUNC_ATTRIBUTE_NUM_REGS => a.numRegs,
        HIP_FUNC_ATTRIBUTE_PTX_VERSION => a.ptxVersion,
        HIP_FUNC_ATTRIBUTE_BINARY_VERSION => a.binaryVersion,
        HIP_FUNC_ATTRIBUTE_CACHE_MODE_CA => a.cacheModeCA,
        HIP_FUNC_ATTRIBUTE_MAX_DYNAMIC_SHARED_SIZE_BYTES => a.maxDynamicSharedSizeBytes,
        HIP_FUNC_ATTRIBUTE_PREFERRED_SHARED_MEMORY_CARVEOUT => a.preferredShmemCarveout,
        _ => return hipErrorInvalidValue,
    };
    *value = v;
    hipSuccess
}

/// A NUL-terminated copy of a kernel name that lives as long as the process, one per name.
fn name_ref(name: &str) -> *const c_char {
    static NAMES: std::sync::Mutex<Vec<std::ffi::CString>> = std::sync::Mutex::new(Vec::new());
    let mut all = NAMES.lock().unwrap();
    if let Some(n) = all.iter().find(|n| n.to_bytes() == name.as_bytes()) {
        return n.as_ptr();
    }
    let n = std::ffi::CString::new(name).unwrap_or_default();
    let p = n.as_ptr();
    all.push(n);
    p
}

pub unsafe fn hipKernelNameRef(f: hipFunction_t) -> *const c_char {
    match function(f) {
        Ok(func) => name_ref(&func.name),
        Err(_) => std::ptr::null(),
    }
}

pub unsafe fn hipKernelNameRefByPtr(hostFunction: *const c_void, _stream: hipStream_t) -> *const c_char {
    match kernel::kernel_of(hostFunction) {
        Ok((_, name)) => name_ref(&name),
        Err(_) => std::ptr::null(),
    }
}

pub unsafe fn hipGetFuncBySymbol(functionPtr: Option<&mut hipFunction_t>, symbolPtr: *const c_void) -> hipError_t {
    let Some(functionPtr) = functionPtr else { return hipErrorInvalidValue };
    let (program, name) = tri!(kernel::find(symbolPtr));
    *functionPtr = Function::handle(&program, name);
    hipSuccess
}

pub unsafe fn hipModuleGetFunctionCount(count: Option<&mut c_uint>, module: hipModule_t) -> hipError_t {
    let Some(count) = count else { return hipErrorInvalidValue };
    let program = tri!(Program::of_module(module.cast()));
    *count = program.kernels.len() as c_uint;
    hipSuccess
}

pub unsafe fn hipModuleLoadFatBinary(module: Option<&mut hipModule_t>, fatbin: *const c_void) -> hipError_t {
    unsafe { hipModuleLoadData(module, fatbin) }
}

pub unsafe fn hipOccupancyAvailableDynamicSMemPerBlock(
    dynamicSmemSize: Option<&mut usize>,
    f: *const c_void,
    numBlocks: c_int,
    blockSize: c_int,
) -> hipError_t {
    let Some(dynamicSmemSize) = dynamicSmemSize else { return hipErrorInvalidValue };
    if blockSize <= 0 {
        return hipErrorInvalidValue;
    }
    let l = tri!(kernel::loaded(f));
    *dynamicSmemSize = tri!(l.available_dynamic(numBlocks, blockSize as u32));
    hipSuccess
}

/// As CLR's: one of HIP's three bank sizes, which change nothing.
pub unsafe fn hipFuncSetSharedMemConfig(func: *const c_void, config: hipSharedMemConfig) -> hipError_t {
    if func.is_null() {
        return hipErrorInvalidDeviceFunction;
    }
    if config > hipSharedMemBankSizeEightByte {
        return hipErrorInvalidValue;
    }
    hipSuccess
}

/// A launch configuration: grid, block, dynamic LDS, stream.
pub type CallConfig = (dim3, dim3, usize, hipStream_t);

thread_local! {
    /// `hipConfigureCall` launches waiting for their arguments and `hipLaunchByPtr`: configuration and the
    /// argument buffer `hipSetupArgument` fills.
    static PENDING: std::cell::RefCell<Vec<(CallConfig, Vec<u8>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub unsafe fn hipConfigureCall(gridDim: dim3, blockDim: dim3, sharedMem: usize, stream: hipStream_t) -> hipError_t {
    PENDING.with(|p| p.borrow_mut().push(((gridDim, blockDim, sharedMem, stream), Vec::new())));
    hipSuccess
}

pub unsafe fn hipSetupArgument(arg: *const c_void, size: usize, offset: usize) -> hipError_t {
    if arg.is_null() && size > 0 {
        return hipErrorInvalidValue;
    }
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        let Some((_, buf)) = p.last_mut() else { return hipErrorInvalidConfiguration };
        if buf.len() < offset + size {
            buf.resize(offset + size, 0);
        }
        buf[offset..offset + size].copy_from_slice(unsafe { std::slice::from_raw_parts(arg.cast::<u8>(), size) });
        hipSuccess
    })
}

pub unsafe fn hipLaunchByPtr(func: *const c_void) -> hipError_t {
    let Some(((grid, block, shared, stream), mut buf)) = PENDING.with(|p| p.borrow_mut().pop()) else {
        return hipErrorInvalidConfiguration;
    };
    let l = tri!(kernel::loaded(func));
    let mut size = buf.len();
    // HIP_LAUNCH_PARAM_BUFFER_POINTER, _SIZE and _END.
    let key = |k: usize| k as *mut c_void;
    let mut extra = [key(1), buf.as_mut_ptr().cast(), key(2), (&raw mut size).cast(), key(3)];
    kernel::launch(&l, grid, block, shared as u32, stream as _, Args::Extra(extra.as_mut_ptr()))
}

/// The address of an exported HIP function: one generated from the HIP declarations, or else one written by
/// hand, found in this library's own symbols. A name with a versioned form (`hipGetDeviceProperties`,
/// `hipChooseDevice`: the headers' macros for their `R0600` functions) gives that form, unless `old` (a caller
/// built before HIP 6.0), as HIP's own lookup does. With `hipEnablePerThreadDefaultStream` in `flags`, a name's
/// `_spt` form, the one using the per-thread default stream, comes first when there is one.
fn proc_address(symbol: *const c_char, old: bool, flags: u64) -> Option<*mut c_void> {
    let name = kernel::c_name(symbol).ok()?;
    // zlocm's own libraries' entry into HIP, which is no export.
    if name == crate::callback::CALLING {
        return Some(crate::callback::calling as *mut c_void);
    }
    #[cfg(target_os = "linux")]
    if let Some(address) = super::storage::proc_address(&name) {
        return Some(address);
    }
    let versioned = format!("{name}{}", if old { "R0000" } else { "R0600" });
    let per_thread = flags & hipEnablePerThreadDefaultStream as u64 != 0;
    [versioned, name]
        .into_iter()
        .flat_map(|n| [per_thread.then(|| format!("{n}_spt")), Some(n)])
        .flatten()
        .find_map(|n| own_symbol(&n))
}

/// `proc_address` written to `out` (null when not found), and whether it was found.
fn lookup(symbol: *const c_char, out: &mut *mut c_void, old: bool, flags: u64) -> bool {
    let found = proc_address(symbol, old, flags);
    *out = found.unwrap_or(std::ptr::null_mut());
    found.is_some()
}

/// The address of `name` among this library's exports: the generated entry points, then its own dynamic symbols
/// (the library is found by an address in it, as it may be loaded with `RTLD_LOCAL`).
fn own_symbol(name: &str) -> Option<*mut c_void> {
    if let Some(p) = crate::entry_point(name) {
        return Some(p.cast_mut());
    }
    let path = zlocm_entry::own_path()?;
    use libloading::os::unix::{Library, RTLD_NOW};
    const RTLD_NOLOAD: c_int = 4;
    // SAFETY: the library is loaded already (`RTLD_NOLOAD`): nothing runs; only the address is taken.
    let lib = unsafe { Library::open(Some(&path), RTLD_NOW | RTLD_NOLOAD) }.ok()?;
    let f = unsafe { lib.get::<*mut c_void>(name.as_bytes()) }.ok()?;
    Some(f.into_raw())
}

/// Whether `hipGetProcAddress`'s version is before HIP 6.0: as `HIP_VERSION_MAJOR * 100 + MINOR` or as
/// `HIP_VERSION` (major * 10,000,000 and up).
fn before_6(version: c_int) -> bool {
    (1..600).contains(&version) || (10_000..60_000_000).contains(&version)
}

pub unsafe fn hipGetProcAddress(
    symbol: *const c_char,
    pfn: Option<&mut *mut c_void>,
    hipVersion: c_int,
    flags: u64,
    symbolStatus: *mut hipDriverProcAddressQueryResult,
) -> hipError_t {
    let Some(pfn) = pfn else { return hipErrorInvalidValue };
    let found = lookup(symbol, pfn, before_6(hipVersion), flags);
    if !symbolStatus.is_null() {
        let s = if found { HIP_GET_PROC_ADDRESS_SUCCESS } else { HIP_GET_PROC_ADDRESS_SYMBOL_NOT_FOUND };
        unsafe { symbolStatus.write(s) };
    }
    if found { hipSuccess } else { hipErrorNotFound }
}

pub unsafe fn hipGetDriverEntryPoint(
    symbol: *const c_char,
    funcPtr: Option<&mut *mut c_void>,
    flags: c_ulonglong,
    driverStatus: *mut hipDriverEntryPointQueryResult,
) -> hipError_t {
    let Some(funcPtr) = funcPtr else { return hipErrorInvalidValue };
    let found = lookup(symbol, funcPtr, false, flags);
    if !driverStatus.is_null() {
        let s = if found { hipDriverEntryPointSuccess } else { hipDriverEntryPointSymbolNotFound };
        unsafe { driverStatus.write(s) };
    }
    if found { hipSuccess } else { hipErrorNotFound }
}

/// The caller uses the per-thread default stream: `hipEnableDefault` means `hipEnablePerThreadDefaultStream`.
pub unsafe fn hipGetDriverEntryPoint_spt(
    symbol: *const c_char,
    funcPtr: Option<&mut *mut c_void>,
    flags: c_ulonglong,
    driverStatus: *mut hipDriverEntryPointQueryResult,
) -> hipError_t {
    let flags =
        if flags == hipEnableDefault as c_ulonglong { hipEnablePerThreadDefaultStream as c_ulonglong } else { flags };
    unsafe { hipGetDriverEntryPoint(symbol, funcPtr, flags, driverStatus) }
}

/// Libraries are modules and their kernels functions: a `hipLibrary_t` is a module handle, a `hipKernel_t` a
/// function handle.
/// A library is a module. As AMD's runtime (hip_library.cpp), JIT options are refused (library options are
/// ignored). AMD's builds the library at its first kernel lookup; zlocm loads it here, so an image that does not
/// load fails here rather than there.
pub unsafe fn hipLibraryLoadData(
    library: *mut hipLibrary_t,
    code: *const c_void,
    _jitOptions: *mut hipJitOption,
    _jitOptionsValues: *mut *mut c_void,
    numJitOptions: c_uint,
    _libraryOptions: *mut hipLibraryOption,
    _libraryOptionValues: *mut *mut c_void,
    _numLibraryOptions: c_uint,
) -> hipError_t {
    if library.is_null() || code.is_null() || numJitOptions > 0 {
        return hipErrorInvalidValue;
    }
    // SAFETY: a library is a module.
    unsafe { hipModuleLoadData(library.cast::<hipModule_t>().as_mut(), code) }
}

/// As `hipLibraryLoadData`; a file that does not exist is `hipErrorInvalidValue`, as in AMD's runtime.
pub unsafe fn hipLibraryLoadFromFile(
    library: *mut hipLibrary_t,
    fileName: *const c_char,
    _jitOptions: *mut hipJitOption,
    _jitOptionsValues: *mut *mut c_void,
    numJitOptions: c_uint,
    _libraryOptions: *mut hipLibraryOption,
    _libraryOptionValues: *mut *mut c_void,
    _numLibraryOptions: c_uint,
) -> hipError_t {
    let exists = kernel::c_name(fileName).is_ok_and(|p| std::path::Path::new(&p).exists());
    if library.is_null() || !exists || numJitOptions > 0 {
        return hipErrorInvalidValue;
    }
    // SAFETY: a library is a module.
    unsafe { hipModuleLoad(library.cast::<hipModule_t>().as_mut(), fileName) }
}

/// As CLR's: a null library is `hipErrorInvalidResourceHandle`; no capture refuses it.
pub unsafe fn hipLibraryUnload(library: hipLibrary_t) -> hipError_t {
    if library.is_null() {
        return hipErrorInvalidResourceHandle;
    }
    tri!(Program::unload(library.cast()));
    hipSuccess
}

pub unsafe fn hipLibraryGetKernel(pKernel: *mut hipKernel_t, library: hipLibrary_t, name: *const c_char) -> hipError_t {
    if pKernel.is_null() || library.is_null() || name.is_null() {
        return hipErrorInvalidValue;
    }
    unsafe { hipModuleGetFunction(pKernel.cast(), library.cast(), name) }
}

pub unsafe fn hipLibraryGetKernelCount(count: Option<&mut c_uint>, library: hipLibrary_t) -> hipError_t {
    unsafe { hipModuleGetFunctionCount(count, library.cast()) }
}

/// The library's kernels, in name order.
pub unsafe fn hipLibraryEnumerateKernels(
    kernels: *mut hipKernel_t,
    numKernels: c_uint,
    library: hipLibrary_t,
) -> hipError_t {
    if kernels.is_null() {
        return hipErrorInvalidValue;
    }
    let program = tri!(Program::of_module(library.cast()));
    let mut names: Vec<&String> = program.kernels.keys().collect();
    names.sort();
    for (k, name) in names.into_iter().take(numKernels as usize).enumerate() {
        unsafe { kernels.add(k).write(Function::handle(&program, name.clone()).cast()) };
    }
    hipSuccess
}

pub unsafe fn hipKernelGetLibrary(library: Option<&mut hipLibrary_t>, kernel: hipKernel_t) -> hipError_t {
    let Some(library) = library else { return hipErrorInvalidValue };
    let func = tri!(function(kernel.cast()));
    *library = func.module().cast();
    hipSuccess
}

pub unsafe fn hipKernelGetName(name: *mut *const c_char, kernel: hipKernel_t) -> hipError_t {
    if name.is_null() {
        return hipErrorInvalidValue;
    }
    let func = tri!(function(kernel.cast()));
    unsafe { name.write(name_ref(&func.name)) };
    hipSuccess
}
