//! Kernel launches and modules: kernels run as their PTX translation (`crate::kernel`).

use super::copy::per_thread;
use crate::imp::ctx::{self, cu, tri};
use crate::kernel::{self, Args, Function, Program};
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::sync::Arc;
use zlocm_hip_sys::*;

pub unsafe fn hipLaunchKernel(
    function_address: *const c_void,
    numBlocks: dim3,
    dimBlocks: dim3,
    args: *mut *mut c_void,
    sharedMemBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    let (program, name) = tri!(kernel::find(function_address));
    let l = tri!(program.load(&name));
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
    if !startEvent.is_null() {
        let r = unsafe { crate::imp::hipEventRecord(startEvent, stream) };
        if r != hipSuccess {
            return r;
        }
    }
    let r = unsafe { hipLaunchKernel(function_address, numBlocks, dimBlocks, args, sharedMemBytes, stream) };
    if r == hipSuccess && !stopEvent.is_null() {
        return unsafe { crate::imp::hipEventRecord(stopEvent, stream) };
    }
    r
}

pub unsafe fn hipModuleLoadData(module: Option<&mut hipModule_t>, image: *const c_void) -> hipError_t {
    let Some(module) = module else { return hipErrorInvalidValue };
    if image.is_null() {
        return hipErrorInvalidValue;
    }
    let bytes = tri!(unsafe { kernel::image_at(image as *const u8) });
    let p = tri!(Program::new(bytes));
    *module = Arc::into_raw(Arc::new(p)) as hipModule_t;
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
    let p = tri!(Program::new(&bytes));
    *module = Arc::into_raw(Arc::new(p)) as hipModule_t;
    hipSuccess
}

pub unsafe fn hipModuleUnload(module: hipModule_t) -> hipError_t {
    if module.is_null() {
        return hipErrorInvalidResourceHandle;
    }
    // SAFETY: `module` came from Arc::into_raw in a module load; functions hold their own references.
    drop(unsafe { Arc::from_raw(module as *const Program) });
    hipSuccess
}

pub unsafe fn hipModuleGetFunction(
    function: *mut hipFunction_t,
    module: hipModule_t,
    kname: *const c_char,
) -> hipError_t {
    if function.is_null() || module.is_null() {
        return hipErrorInvalidValue;
    }
    let name = tri!(kernel::c_name(kname));
    // SAFETY: `module` is a live module handle; take a reference for the function.
    let program = unsafe {
        Arc::increment_strong_count(module as *const Program);
        Arc::from_raw(module as *const Program)
    };
    if !program.kernels.contains_key(&name) {
        if crate::entry::tracing() {
            eprintln!("zlocm: no kernel {name} in the module");
        }
        return hipErrorNotFound;
    }
    unsafe { *function = Function { program, name }.into_handle() };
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
    let func = tri!(function(f));
    let l = tri!(func.program.load(&func.name));
    let args = match (kernelParams.is_null(), extra.is_null()) {
        (false, _) => Args::Pointers(kernelParams),
        (true, false) => Args::Extra(extra),
        (true, true) => Args::Pointers(std::ptr::null_mut()),
    };
    let grid = dim3 { x: gridDimX, y: gridDimY, z: gridDimZ };
    let block = dim3 { x: blockDimX, y: blockDimY, z: blockDimZ };
    kernel::launch(&l, grid, block, sharedMemBytes, stream as _, args)
}

/// Returns the error of a HIP call that fails.
macro_rules! ok {
    ($e:expr) => {
        match $e {
            hipSuccess => {}
            e => return e,
        }
    };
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
    if !startEvent.is_null() {
        ok!(unsafe { super::stream::hipEventRecord(startEvent, hStream) });
    }
    ok!(unsafe {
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
    });
    if !stopEvent.is_null() {
        ok!(unsafe { super::stream::hipEventRecord(stopEvent, hStream) });
    }
    hipSuccess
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
        maxThreadsPerBlock: k.max_flat_workgroup_size.max(1) as c_int,
        sharedSizeBytes: k.group_segment_fixed_size as usize,
        localSizeBytes: k.private_segment_fixed_size as usize,
        maxDynamicSharedSizeBytes: (crate::imp::ctx::profile().lds_per_workgroup - k.group_segment_fixed_size) as c_int,
        numRegs: 32,
        ..Default::default()
    })
}

/// The kernel `func` names: a kernel's host stub or, as HIP takes too, a function handle (`hipFunction_t`).
fn kernel_of(func: *const c_void) -> Result<(Arc<Program>, String), hipError_t> {
    kernel::find(func).or_else(|e| Function::of_handle(func).map(|f| (f.program.clone(), f.name.clone())).ok_or(e))
}

pub unsafe fn hipFuncGetAttributes(attr: Option<&mut hipFuncAttributes>, func: *const c_void) -> hipError_t {
    let Some(attr) = attr else { return hipErrorInvalidValue };
    let (program, name) = tri!(kernel_of(func));
    *attr = tri!(attributes(&program, &name));
    hipSuccess
}

pub unsafe fn hipFuncSetAttribute(func: *const c_void, _attr: hipFuncAttribute, _value: c_int) -> hipError_t {
    // Dynamic shared memory above 48 KiB is allowed at launch.
    tri!(kernel_of(func));
    hipSuccess
}

pub unsafe fn hipFuncSetCacheConfig(func: *const c_void, _config: hipFuncCache_t) -> hipError_t {
    tri!(kernel_of(func));
    hipSuccess
}

pub unsafe fn hipModuleGetGlobal(
    dptr: *mut hipDeviceptr_t,
    bytes: *mut usize,
    hmod: hipModule_t,
    name: *const c_char,
) -> hipError_t {
    if hmod.is_null() {
        return hipErrorInvalidResourceHandle;
    }
    let name = tri!(kernel::c_name(name));
    // SAFETY: a live module handle.
    let program = unsafe { &*(hmod as *const Program) };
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

/// The device address `offset` bytes into the variable of `symbol`, with `bytes` of it in range.
fn symbol_range(symbol: *const c_void, offset: usize, bytes: usize) -> Result<*mut c_void, hipError_t> {
    let (addr, size) = kernel::symbol(symbol)?;
    if offset.checked_add(bytes).is_none_or(|end| end > size) {
        return Err(hipErrorInvalidValue);
    }
    Ok((addr + offset as u64) as *mut c_void)
}

pub unsafe fn hipMemcpyToSymbol(
    symbol: *const c_void,
    src: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let dst = tri!(symbol_range(symbol, offset, sizeBytes));
    unsafe { crate::imp::hipMemcpy(dst, src, sizeBytes, kind) }
}

pub unsafe fn hipMemcpyFromSymbol(
    dst: *mut c_void,
    symbol: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let src = tri!(symbol_range(symbol, offset, sizeBytes));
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
    let dst = tri!(symbol_range(symbol, offset, sizeBytes));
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
    let src = tri!(symbol_range(symbol, offset, sizeBytes));
    unsafe { crate::imp::hipMemcpyAsync(dst, src, sizeBytes, kind, stream) }
}

/// The loaded kernel behind a module function handle.
fn module_function(f: hipFunction_t) -> Result<Arc<kernel::Loaded>, hipError_t> {
    let func = function(f)?;
    func.program.load(&func.name)
}

/// The loaded kernel behind a host stub.
fn stub_function(f: *const c_void) -> Result<Arc<kernel::Loaded>, hipError_t> {
    let (program, name) = kernel::find(f)?;
    program.load(&name)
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
    potential_block_size(stub_function(f), gridSize, blockSize, dynSharedMemPerBlk, blockSizeLimit)
}

pub unsafe fn hipModuleOccupancyMaxPotentialBlockSize(
    gridSize: *mut c_int,
    blockSize: *mut c_int,
    f: hipFunction_t,
    dynSharedMemPerBlk: usize,
    blockSizeLimit: c_int,
) -> hipError_t {
    potential_block_size(module_function(f), gridSize, blockSize, dynSharedMemPerBlk, blockSizeLimit)
}

pub unsafe fn hipModuleOccupancyMaxPotentialBlockSizeWithFlags(
    gridSize: *mut c_int,
    blockSize: *mut c_int,
    f: hipFunction_t,
    dynSharedMemPerBlk: usize,
    blockSizeLimit: c_int,
    _flags: c_uint,
) -> hipError_t {
    potential_block_size(module_function(f), gridSize, blockSize, dynSharedMemPerBlk, blockSizeLimit)
}

pub unsafe fn hipOccupancyMaxActiveBlocksPerMultiprocessor(
    numBlocks: *mut c_int,
    f: *const c_void,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
) -> hipError_t {
    active_blocks(stub_function(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

pub unsafe fn hipOccupancyMaxActiveBlocksPerMultiprocessorWithFlags(
    numBlocks: *mut c_int,
    f: *const c_void,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
    _flags: c_uint,
) -> hipError_t {
    active_blocks(stub_function(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

pub unsafe fn hipModuleOccupancyMaxActiveBlocksPerMultiprocessor(
    numBlocks: *mut c_int,
    f: hipFunction_t,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
) -> hipError_t {
    active_blocks(module_function(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

pub unsafe fn hipModuleOccupancyMaxActiveBlocksPerMultiprocessorWithFlags(
    numBlocks: *mut c_int,
    f: hipFunction_t,
    blockSize: c_int,
    dynSharedMemPerBlk: usize,
    _flags: c_uint,
) -> hipError_t {
    active_blocks(module_function(f), numBlocks, blockSize, dynSharedMemPerBlk)
}

/// A cooperative launch: CUDA guarantees every workgroup is resident at once, and grid-wide synchronization
/// (`__ockl_grid_sync`) gets the buffer it counts arrivals in through `hidden_multigrid_sync_arg`: 48 zeroed
/// bytes, the workgroup count at byte 40. The buffer lives on the stream for the one launch.
fn launch_cooperative(
    l: &kernel::Loaded,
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
        let mut info = [0u8; 48];
        let groups = grid.x.saturating_mul(grid.y).saturating_mul(grid.z);
        info[40..44].copy_from_slice(&groups.to_le_bytes());
        cu!((d.cuMemAllocAsync)(&mut sync, info.len(), s));
        // A copy from pageable memory has read the source when it returns.
        cu!((d.cuMemcpyAsync)(sync, info.as_ptr() as usize as u64, info.len(), s));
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
    let (program, name) = tri!(kernel::find(f));
    let l = tri!(program.load(&name));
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
    let func = tri!(function(f));
    let l = tri!(func.program.load(&func.name));
    let grid = dim3 { x: gridDimX, y: gridDimY, z: gridDimZ };
    let block = dim3 { x: blockDimX, y: blockDimY, z: blockDimZ };
    launch_cooperative(&l, grid, block, sharedMemBytes, stream, Args::Pointers(kernelParams))
}

/// Cooperative launches on several devices, each its own cooperative grid: grid-wide synchronization holds within
/// each device's grid; there is no multi-grid synchronization across devices.
pub unsafe fn hipModuleLaunchCooperativeKernelMultiDevice(
    launchParamsList: *mut hipFunctionLaunchParams,
    numDevices: c_uint,
    _flags: c_uint,
) -> hipError_t {
    if launchParamsList.is_null() {
        return hipErrorInvalidValue;
    }
    for k in 0..numDevices as usize {
        let p = unsafe { &*launchParamsList.add(k) };
        ok!(unsafe {
            hipModuleLaunchCooperativeKernel(
                p.function,
                p.gridDimX,
                p.gridDimY,
                p.gridDimZ,
                p.blockDimX,
                p.blockDimY,
                p.blockDimZ,
                p.sharedMemBytes,
                p.hStream,
                p.kernelParams,
            )
        });
    }
    hipSuccess
}

/// Runs each launch on its stream's device; with `cooperative`, as cooperative launches.
unsafe fn launch_each(list: *mut hipLaunchParams, n: c_int, cooperative: bool) -> hipError_t {
    if list.is_null() || n < 0 {
        return hipErrorInvalidValue;
    }
    let saved = ctx::current();
    let mut r = hipSuccess;
    for k in 0..n as usize {
        let p = unsafe { &*list.add(k) };
        let mut device = saved;
        if unsafe { super::hipStreamGetDevice(p.stream, Some(&mut device)) } == hipSuccess {
            let _ = ctx::set_current(device);
        }
        r = unsafe {
            if cooperative {
                hipLaunchCooperativeKernel(p.func, p.gridDim, p.blockDim, p.args, p.sharedMem as c_uint, p.stream)
            } else {
                hipLaunchKernel(p.func, p.gridDim, p.blockDim, p.args, p.sharedMem, p.stream)
            }
        };
        if r != hipSuccess {
            break;
        }
    }
    let _ = ctx::set_current(saved);
    r
}

/// As `hipModuleLaunchCooperativeKernelMultiDevice`: one cooperative grid per device.
pub unsafe fn hipLaunchCooperativeKernelMultiDevice(
    launchParamsList: *mut hipLaunchParams,
    numDevices: c_int,
    _flags: c_uint,
) -> hipError_t {
    unsafe { launch_each(launchParamsList, numDevices, true) }
}

pub unsafe fn hipExtLaunchMultiKernelMultiDevice(
    launchParamsList: *mut hipLaunchParams,
    numDevices: c_int,
    _flags: c_uint,
) -> hipError_t {
    unsafe { launch_each(launchParamsList, numDevices, false) }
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
    let (program, name) = tri!(kernel::find(fPtr));
    let l = tri!(program.load(&name));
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
    let func = tri!(function(f));
    let l = tri!(func.program.load(&func.name));
    let grid = dim3 { x: c.gridDimX, y: c.gridDimY, z: c.gridDimZ };
    let block = dim3 { x: c.blockDimX, y: c.blockDimY, z: c.blockDimZ };
    let args = match (params.is_null(), extra.is_null()) {
        (false, _) => Args::Pointers(params),
        (true, false) => Args::Extra(extra),
        (true, true) => Args::Pointers(std::ptr::null_mut()),
    };
    if !c.attrs.is_null() && cooperative(c.attrs, c.numAttrs) {
        launch_cooperative(&l, grid, block, c.sharedMemBytes, c.hStream, args)
    } else {
        kernel::launch(&l, grid, block, c.sharedMemBytes, c.hStream as _, args)
    }
}

/// The function of a `hipFunction_t`.
pub(crate) fn function<'a>(f: hipFunction_t) -> Result<&'a Function, hipError_t> {
    Function::of_handle(f.cast()).ok_or(hipErrorInvalidResourceHandle)
}

pub unsafe fn hipFuncGetAttribute(
    value: Option<&mut c_int>,
    attrib: hipFunction_attribute,
    hfunc: hipFunction_t,
) -> hipError_t {
    let Some(value) = value else { return hipErrorInvalidValue };
    let func = tri!(function(hfunc));
    let a = tri!(attributes(&func.program, &func.name));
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
    match kernel::find(hostFunction) {
        Ok((_, name)) => name_ref(&name),
        Err(_) => std::ptr::null(),
    }
}

pub unsafe fn hipGetFuncBySymbol(functionPtr: Option<&mut hipFunction_t>, symbolPtr: *const c_void) -> hipError_t {
    let Some(functionPtr) = functionPtr else { return hipErrorInvalidValue };
    let (program, name) = tri!(kernel::find(symbolPtr));
    *functionPtr = Function { program, name }.into_handle();
    hipSuccess
}

pub unsafe fn hipModuleGetFunctionCount(count: Option<&mut c_uint>, module: hipModule_t) -> hipError_t {
    let Some(count) = count else { return hipErrorInvalidValue };
    if module.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: a live module handle.
    let program = unsafe { &*(module as *const Program) };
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
    let (program, name) = tri!(kernel::find(f));
    let l = tri!(program.load(&name));
    *dynamicSmemSize = tri!(l.available_dynamic(numBlocks, blockSize as u32));
    hipSuccess
}

pub unsafe fn hipFuncSetSharedMemConfig(func: *const c_void, _config: hipSharedMemConfig) -> hipError_t {
    tri!(kernel_of(func));
    hipSuccess
}

/// A launch configuration: grid, block, dynamic LDS, stream.
type CallConfig = (dim3, dim3, usize, hipStream_t);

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
    let (program, name) = tri!(kernel::find(func));
    let l = tri!(program.load(&name));
    let mut size = buf.len();
    // HIP_LAUNCH_PARAM_BUFFER_POINTER, _SIZE and _END.
    let key = |k: usize| k as *mut c_void;
    let mut extra = [key(1), buf.as_mut_ptr().cast(), key(2), (&raw mut size).cast(), key(3)];
    kernel::launch(&l, grid, block, shared as u32, stream as _, Args::Extra(extra.as_mut_ptr()))
}

/// The address of an exported HIP function: one generated from the HIP declarations, or else one written by
/// hand, found in this library's own symbols. A name with a versioned form (`hipGetDeviceProperties`,
/// `hipChooseDevice`: the headers' macros for their `R0600` functions) gives that form, unless `old` (a caller
/// built before HIP 6.0), as HIP's own lookup does.
fn proc_address(symbol: *const c_char, old: bool) -> Option<*mut c_void> {
    let name = kernel::c_name(symbol).ok()?;
    let names = if old { [format!("{name}R0000"), name.clone()] } else { [format!("{name}R0600"), name.clone()] };
    names.iter().find_map(|n| own_symbol(n))
}

/// The address of `name` among this library's exports: the generated entry points, then its own dynamic symbols
/// (the library is found by an address in it, as it may be loaded with `RTLD_LOCAL`).
fn own_symbol(name: &str) -> Option<*mut c_void> {
    if let Some(p) = crate::entry_point(name) {
        return Some(p.cast_mut());
    }
    #[repr(C)]
    struct DlInfo {
        fname: *const c_char,
        fbase: *mut c_void,
        sname: *const c_char,
        saddr: *mut c_void,
    }
    unsafe extern "C" {
        fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
    }
    let mut info = DlInfo {
        fname: std::ptr::null(),
        fbase: std::ptr::null_mut(),
        sname: std::ptr::null(),
        saddr: std::ptr::null_mut(),
    };
    // SAFETY: `info` is written by the call; `fname`, when set, is a NUL-terminated path the loader keeps.
    let path = unsafe {
        if dladdr(own_symbol as *const c_void, &mut info) == 0 || info.fname.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr(info.fname).to_str().ok()?
    };
    use libloading::os::unix::{Library, RTLD_NOW};
    const RTLD_NOLOAD: c_int = 4;
    // SAFETY: the library is loaded already (`RTLD_NOLOAD`): nothing runs; only the address is taken.
    let lib = unsafe { Library::open(Some(path), RTLD_NOW | RTLD_NOLOAD) }.ok()?;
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
    _flags: u64,
    symbolStatus: *mut hipDriverProcAddressQueryResult,
) -> hipError_t {
    let Some(pfn) = pfn else { return hipErrorInvalidValue };
    let found = proc_address(symbol, before_6(hipVersion));
    *pfn = found.unwrap_or(std::ptr::null_mut());
    if !symbolStatus.is_null() {
        let s = if found.is_some() { HIP_GET_PROC_ADDRESS_SUCCESS } else { HIP_GET_PROC_ADDRESS_SYMBOL_NOT_FOUND };
        unsafe { symbolStatus.write(s) };
    }
    if found.is_some() { hipSuccess } else { hipErrorNotFound }
}

pub unsafe fn hipGetDriverEntryPoint(
    symbol: *const c_char,
    funcPtr: Option<&mut *mut c_void>,
    _flags: c_ulonglong,
    driverStatus: *mut hipDriverEntryPointQueryResult,
) -> hipError_t {
    let Some(funcPtr) = funcPtr else { return hipErrorInvalidValue };
    let found = proc_address(symbol, false);
    *funcPtr = found.unwrap_or(std::ptr::null_mut());
    if !driverStatus.is_null() {
        let s = if found.is_some() { hipDriverEntryPointSuccess } else { hipDriverEntryPointSymbolNotFound };
        unsafe { driverStatus.write(s) };
    }
    if found.is_some() { hipSuccess } else { hipErrorNotFound }
}

pub unsafe fn hipGetDriverEntryPoint_spt(
    symbol: *const c_char,
    funcPtr: Option<&mut *mut c_void>,
    flags: c_ulonglong,
    driverStatus: *mut hipDriverEntryPointQueryResult,
) -> hipError_t {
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
    if kernels.is_null() || library.is_null() {
        return hipErrorInvalidValue;
    }
    let raw = library as *const Program;
    let program = unsafe {
        Arc::increment_strong_count(raw);
        Arc::from_raw(raw)
    };
    let mut names: Vec<&String> = program.kernels.keys().collect();
    names.sort();
    for (k, name) in names.into_iter().take(numKernels as usize).enumerate() {
        let f = Function { program: program.clone(), name: name.clone() };
        unsafe { kernels.add(k).write(f.into_handle() as hipKernel_t) };
    }
    hipSuccess
}

pub unsafe fn hipKernelGetLibrary(library: Option<&mut hipLibrary_t>, kernel: hipKernel_t) -> hipError_t {
    let Some(library) = library else { return hipErrorInvalidValue };
    let func = tri!(function(kernel.cast()));
    *library = Arc::as_ptr(&func.program) as hipLibrary_t;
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
