//! Kernel launches and modules: kernels run as their PTX translation (`crate::kernel`).

use super::conv::per_thread;
use crate::imp::ctx::{self, cu, tri};
use crate::kernel::{self, Args, Function, Loaded, Program, dim};
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::sync::Arc;
use zlocm_hip_sys::*;

/// The function of a `hipFunction_t`.
fn function<'a>(f: hipFunction_t) -> Result<&'a Function, hipError_t> {
    Function::of_handle(f.cast()).ok_or(hipErrorInvalidResourceHandle)
}

/// The kernel of a `hipFunction_t`, loaded on the current device.
fn module_kernel(f: hipFunction_t) -> Result<Arc<Loaded>, hipError_t> {
    function(f)?.load()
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
    *module = tri!(Program::new(bytes)).into_module().cast();
    hipSuccess
}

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
    *module = tri!(Program::new(&bytes)).into_module().cast();
    hipSuccess
}

/// Unloads the module: its kernels' device code and image are freed once no launch made before holds them, and its
/// function handles answer `hipErrorInvalidResourceHandle` from then on.
pub unsafe fn hipModuleUnload(module: hipModule_t) -> hipError_t {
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

/// `hipModuleLaunchKernel` with sizes in threads, as OpenCL counts them, and events recorded around the launch. A
/// size that is not a multiple of its workgroup's runs whole workgroups: CUDA has no partial ones.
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
    _flags: u32,
) -> hipError_t {
    let groups = |global: u32, local: u32| if local == 0 { 0 } else { global.div_ceil(local) };
    with_events(startEvent, stopEvent, hStream, || unsafe {
        hipModuleLaunchKernel(
            f,
            groups(globalWorkSizeX, localWorkSizeX),
            groups(globalWorkSizeY, localWorkSizeY),
            groups(globalWorkSizeZ, localWorkSizeZ),
            localWorkSizeX,
            localWorkSizeY,
            localWorkSizeZ,
            sharedMemBytes as c_uint,
            hStream,
            kernelParams,
            extra,
        )
    })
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

/// What HIP reports of a kernel before (or without) running it.
fn attributes(program: &Program, name: &str) -> Result<hipFuncAttributes, hipError_t> {
    let k = program.kernels.get(name).ok_or(hipErrorInvalidDeviceFunction)?;
    Ok(hipFuncAttributes {
        binaryVersion: 95,
        ptxVersion: 95,
        maxThreadsPerBlock: kernel::max_threads(k) as c_int,
        sharedSizeBytes: k.group_segment_fixed_size as usize,
        localSizeBytes: k.private_segment_fixed_size as usize,
        maxDynamicSharedSizeBytes: (ctx::profile().lds_per_workgroup - k.group_segment_fixed_size) as c_int,
        numRegs: 32,
        ..Default::default()
    })
}

pub unsafe fn hipFuncGetAttributes(attr: Option<&mut hipFuncAttributes>, func: *const c_void) -> hipError_t {
    let Some(attr) = attr else { return hipErrorInvalidValue };
    let (program, name) = tri!(kernel::kernel_of(func));
    *attr = tri!(attributes(&program, &name));
    hipSuccess
}

pub unsafe fn hipFuncSetAttribute(func: *const c_void, _attr: hipFuncAttribute, _value: c_int) -> hipError_t {
    // Dynamic shared memory above 48 KiB is allowed at launch.
    tri!(kernel::kernel_of(func));
    hipSuccess
}

pub unsafe fn hipFuncSetCacheConfig(func: *const c_void, _config: hipFuncCache_t) -> hipError_t {
    tri!(kernel::kernel_of(func));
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
    let src = tri!(kernel::symbol_range(symbol, offset, sizeBytes));
    unsafe { crate::imp::hipMemcpy(dst, src, sizeBytes, kind) }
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

/// A cooperative launch: CUDA guarantees every workgroup is resident at once, and grid-wide synchronization
/// (`__ockl_grid_sync`) gets the buffer it counts arrivals in through `hidden_multigrid_sync_arg`: 48 zeroed
/// bytes, the workgroup count at byte 40. The buffer lives on the stream for the one launch.
fn launch_cooperative(
    l: &Arc<kernel::Loaded>,
    grid: dim3,
    block: dim3,
    shared: u32,
    stream: hipStream_t,
    args: Args,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let s: zlocm_cuda::CUstream = stream.cast();
    let mut sync = 0;
    if kernel::wants_grid_sync(l) {
        let groups = grid.x.saturating_mul(grid.y).saturating_mul(grid.z);
        cu!((d.cuMemAllocAsync)(&mut sync, 48, s));
        // Fills, not a copy from the host: those wait for the stream's work before returning.
        cu!((d.cuMemsetD8Async)(sync, 0, 48, s));
        cu!((d.cuMemsetD32Async)(sync + 40, groups, 1, s));
    }
    let r = match kernel::prepare(l, grid, block, shared, args, sync) {
        Ok(mut p) => p.launch(s, true),
        Err(e) => e,
    };
    if sync != 0 {
        unsafe { (d.cuMemFreeAsync)(sync, s) };
    }
    r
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
    launch_cooperative(&l, gridDim, blockDimX, sharedMemBytes, stream, Args::Pointers(kernelParams))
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
    launch_cooperative(&l, grid, block, sharedMemBytes, stream, Args::Pointers(kernelParams))
}

/// Cooperative launches on several devices, each its own cooperative grid on its stream's device: grid-wide
/// synchronization holds within each device's grid; there is no multi-grid synchronization across devices.
pub unsafe fn hipModuleLaunchCooperativeKernelMultiDevice(
    launchParamsList: *mut hipFunctionLaunchParams,
    numDevices: c_uint,
    flags: c_uint,
) -> hipError_t {
    let list = tri!(unsafe { launch_list(launchParamsList, numDevices as usize) });
    let streams: Vec<_> = list.iter().map(|p| p.hStream).collect();
    launch_on_devices(&streams, flags, |k| {
        let p = &list[k];
        let l = tri!(module_kernel(p.function));
        let (grid, block) = (dim(p.gridDimX, p.gridDimY, p.gridDimZ), dim(p.blockDimX, p.blockDimY, p.blockDimZ));
        launch_cooperative(&l, grid, block, p.sharedMemBytes, p.hStream, Args::Pointers(p.kernelParams))
    })
}

/// The `n` launch parameters at `list`.
unsafe fn launch_list<'a, T>(list: *mut T, n: usize) -> Result<&'a [T], hipError_t> {
    if list.is_null() {
        return Err(hipErrorInvalidValue);
    }
    // SAFETY: the caller's list holds `n` entries.
    Ok(unsafe { std::slice::from_raw_parts(list, n) })
}

/// Runs `launch(k)` for each of `streams` with the stream's device current, the current device restored after.
/// Unless `flags` has `hipCooperativeLaunchMultiDeviceNoPreSync`, each launch waits for the work submitted before
/// it to all the streams; unless it has `hipCooperativeLaunchMultiDeviceNoPostSync`, work submitted after it to
/// any of the streams waits for all the launches.
fn launch_on_devices(
    streams: &[hipStream_t],
    flags: c_uint,
    mut launch: impl FnMut(usize) -> hipError_t,
) -> hipError_t {
    let saved = ctx::current();
    let devices: Vec<c_int> = streams
        .iter()
        .map(|&s| {
            let mut device = saved;
            // SAFETY: a stream of the caller's.
            match unsafe { super::hipStreamGetDevice(s, Some(&mut device)) } {
                hipSuccess => device,
                _ => saved,
            }
        })
        .collect();
    let mut run = || -> Result<(), hipError_t> {
        if flags & hipCooperativeLaunchMultiDeviceNoPreSync == 0 {
            join(streams, &devices)?;
        }
        for (k, &device) in devices.iter().enumerate() {
            ctx::set_current(device)?;
            match launch(k) {
                hipSuccess => {}
                e => return Err(e),
            }
        }
        if flags & hipCooperativeLaunchMultiDeviceNoPostSync == 0 {
            join(streams, &devices)?;
        }
        Ok(())
    };
    let r = run();
    let _ = ctx::set_current(saved);
    r.err().unwrap_or(hipSuccess)
}

/// Makes each of `streams` (each on its device of `devices`) wait for the work submitted so far to all of them.
fn join(streams: &[hipStream_t], devices: &[c_int]) -> Result<(), hipError_t> {
    /// `CU_EVENT_DISABLE_TIMING`.
    const DISABLE_TIMING: c_uint = 2;
    let mut events = Vec::with_capacity(streams.len());
    let mut record = || -> Result<(), hipError_t> {
        for (&s, &device) in streams.iter().zip(devices) {
            ctx::set_current(device)?;
            let d = ctx::bind()?;
            let mut e = std::ptr::null_mut();
            // SAFETY: a new event, recorded on a stream of its device.
            ctx::check(unsafe { (d.cuEventCreate)(&mut e, DISABLE_TIMING) })?;
            events.push((device, e));
            ctx::check(unsafe { (d.cuEventRecord)(e, s.cast()) })?;
        }
        for (&s, &device) in streams.iter().zip(devices) {
            ctx::set_current(device)?;
            let d = ctx::bind()?;
            for &(_, e) in &events {
                // SAFETY: recorded events; CUDA lets a stream wait for another device's.
                ctx::check(unsafe { (d.cuStreamWaitEvent)(s.cast(), e, 0) })?;
            }
        }
        Ok(())
    };
    let r = record();
    for (device, e) in events {
        if let (Ok(()), Ok(d)) = (ctx::set_current(device), ctx::bind()) {
            // SAFETY: an event made above; CUDA keeps it until the waits on it are done.
            unsafe { (d.cuEventDestroy_v2)(e) };
        }
    }
    r
}

/// Launches on several devices, each on its stream's device; with `cooperative`, as cooperative launches.
unsafe fn launch_each(list: *mut hipLaunchParams, n: c_int, flags: c_uint, cooperative: bool) -> hipError_t {
    if n < 0 {
        return hipErrorInvalidValue;
    }
    let list = tri!(unsafe { launch_list(list, n as usize) });
    let streams: Vec<_> = list.iter().map(|p| p.stream).collect();
    launch_on_devices(&streams, flags, |k| {
        let p = &list[k];
        let l = tri!(kernel::loaded(p.func));
        let (shared, args) = (p.sharedMem as c_uint, Args::Pointers(p.args));
        match cooperative {
            true => launch_cooperative(&l, p.gridDim, p.blockDim, shared, p.stream, args),
            false => kernel::launch(&l, p.gridDim, p.blockDim, shared, p.stream.cast(), args),
        }
    })
}

/// As `hipModuleLaunchCooperativeKernelMultiDevice`: one cooperative grid per device.
pub unsafe fn hipLaunchCooperativeKernelMultiDevice(
    launchParamsList: *mut hipLaunchParams,
    numDevices: c_int,
    flags: c_uint,
) -> hipError_t {
    unsafe { launch_each(launchParamsList, numDevices, flags, true) }
}

/// Independent launches, each on its stream's device; `flags` is reserved.
pub unsafe fn hipExtLaunchMultiKernelMultiDevice(
    launchParamsList: *mut hipLaunchParams,
    numDevices: c_int,
    _flags: c_uint,
) -> hipError_t {
    let independent = hipCooperativeLaunchMultiDeviceNoPreSync | hipCooperativeLaunchMultiDeviceNoPostSync;
    unsafe { launch_each(launchParamsList, numDevices, independent, false) }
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

/// Whether launch attributes ask for a cooperative launch; the others (priority, access policy, sync domains)
/// are hints a translated kernel runs correctly without.
fn cooperative(attrs: *const hipLaunchAttribute, n: c_uint) -> bool {
    (0..n as usize).any(|k| {
        let a = unsafe { &*attrs.add(k) };
        // SAFETY: the value of a cooperative attribute is its int.
        a.id == hipLaunchAttributeCooperative && unsafe { *(&raw const a.__bindgen_anon_1).cast::<c_int>() } != 0
    })
}

pub unsafe fn hipLaunchKernelExC(
    config: Option<&hipLaunchConfig_t>,
    fPtr: *const c_void,
    args: *mut *mut c_void,
) -> hipError_t {
    let Some(c) = config else { return hipErrorInvalidValue };
    let l = tri!(kernel::loaded(fPtr));
    let shared = c.dynamicSmemBytes as u32;
    if !c.attrs.is_null() && cooperative(c.attrs, c.numAttrs) {
        launch_cooperative(&l, c.gridDim, c.blockDim, shared, c.stream, Args::Pointers(args))
    } else {
        kernel::launch(&l, c.gridDim, c.blockDim, shared, c.stream as _, Args::Pointers(args))
    }
}

pub unsafe fn hipDrvLaunchKernelEx(
    config: Option<&HIP_LAUNCH_CONFIG>,
    f: hipFunction_t,
    params: *mut *mut c_void,
    extra: *mut *mut c_void,
) -> hipError_t {
    let Some(c) = config else { return hipErrorInvalidValue };
    let l = tri!(module_kernel(f));
    let (grid, block) = (dim(c.gridDimX, c.gridDimY, c.gridDimZ), dim(c.blockDimX, c.blockDimY, c.blockDimZ));
    let args = Args::new(params, extra);
    if !c.attrs.is_null() && cooperative(c.attrs, c.numAttrs) {
        launch_cooperative(&l, grid, block, c.sharedMemBytes, c.hStream, args)
    } else {
        kernel::launch(&l, grid, block, c.sharedMemBytes, c.hStream as _, args)
    }
}

pub unsafe fn hipFuncGetAttribute(
    value: Option<&mut c_int>,
    attrib: hipFunction_attribute,
    hfunc: hipFunction_t,
) -> hipError_t {
    let Some(value) = value else { return hipErrorInvalidValue };
    let func = tri!(function(hfunc));
    let program = tri!(func.program());
    let a = tri!(attributes(&program, &func.name));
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

pub unsafe fn hipFuncSetSharedMemConfig(func: *const c_void, _config: hipSharedMemConfig) -> hipError_t {
    tri!(kernel::kernel_of(func));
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
    if name == crate::callback::NAME {
        return Some(crate::callback::launch_with_function as *mut c_void);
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
pub unsafe fn hipLibraryLoadData(
    library: *mut hipLibrary_t,
    code: *const c_void,
    _jitOptions: *mut hipJitOption,
    _jitOptionsValues: *mut *mut c_void,
    _numJitOptions: c_uint,
    _libraryOptions: *mut hipLibraryOption,
    _libraryOptionValues: *mut *mut c_void,
    _numLibraryOptions: c_uint,
) -> hipError_t {
    // SAFETY: a library is a module.
    unsafe { hipModuleLoadData(library.cast::<hipModule_t>().as_mut(), code) }
}

pub unsafe fn hipLibraryLoadFromFile(
    library: *mut hipLibrary_t,
    fileName: *const c_char,
    _jitOptions: *mut hipJitOption,
    _jitOptionsValues: *mut *mut c_void,
    _numJitOptions: c_uint,
    _libraryOptions: *mut hipLibraryOption,
    _libraryOptionValues: *mut *mut c_void,
    _numLibraryOptions: c_uint,
) -> hipError_t {
    // SAFETY: a library is a module.
    unsafe { hipModuleLoad(library.cast::<hipModule_t>().as_mut(), fileName) }
}

pub unsafe fn hipLibraryUnload(library: hipLibrary_t) -> hipError_t {
    unsafe { hipModuleUnload(library.cast()) }
}

pub unsafe fn hipLibraryGetKernel(pKernel: *mut hipKernel_t, library: hipLibrary_t, name: *const c_char) -> hipError_t {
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
