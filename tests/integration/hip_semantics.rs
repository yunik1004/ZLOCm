//! Runtime answers that follow AMD's runtime (CLR, hipamd/src) rather than CUDA's: error strings, event, host
//! allocation, stream and device flags and their refusals, coherency advice, links, device choice, function
//! attributes, graph node parameters, and what hipDeviceReset releases. Each test returns early, passing, when no
//! CUDA device is present.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipChooseDeviceR0600, hipDeviceGetStreamPriorityRange, hipDevicePrimaryCtxReset, hipDevicePrimaryCtxSetFlags,
    hipDeviceReset, hipDeviceSynchronize, hipDrvGetErrorName, hipDrvGetErrorString, hipDrvLaunchKernelEx,
    hipEventCreateWithFlags, hipEventDestroy, hipEventRecord, hipEventSynchronize, hipExtGetLinkTypeAndHopCount,
    hipFree, hipFuncGetAttributes, hipFuncSetAttribute, hipFuncSetCacheConfig, hipFuncSetSharedMemConfig,
    hipGetDeviceCount, hipGetDeviceFlags, hipGetErrorString, hipGetLastError, hipGraphDestroy, hipGraphGetNodes,
    hipGraphKernelNodeGetParams, hipGraphMemcpyNodeGetParams, hipGraphNodeGetType, hipGraphNodeSetParams, hipHostAlloc,
    hipHostFree, hipHostGetFlags, hipHostMalloc, hipMalloc, hipMallocManaged, hipMemAdvise, hipMemGetInfo,
    hipMemRangeGetAttribute, hipMemcpyAsync, hipMemset, hipModuleLaunchKernel, hipSetDeviceFlags,
    hipStreamBeginCapture, hipStreamCreate, hipStreamCreateWithFlags, hipStreamCreateWithPriority, hipStreamDestroy,
    hipStreamEndCapture, hipStreamGetPriority, hipStreamSynchronize,
};
use common::*;
use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use zlocm_hip_sys::*;

/// Serializes the tests: hipDeviceReset releases what other tests hold.
static LOCK: Mutex<()> = Mutex::new(());

fn device() -> Option<std::sync::MutexGuard<'static, ()>> {
    have_device().then(|| LOCK.lock().unwrap_or_else(|e| e.into_inner()))
}

#[test]
fn error_strings_are_descriptions() {
    let s = |e| unsafe { CStr::from_ptr(hipGetErrorString(e)) }.to_str().unwrap().to_string();
    assert_eq!(s(hipSuccess), "no error");
    assert_eq!(s(hipErrorInvalidValue), "invalid argument");
    assert_eq!(s(hipErrorOutOfMemory), "out of memory");
    assert_eq!(s(12345), "unknown error");
    let mut p = null();
    ok!(hipDrvGetErrorString(hipErrorInvalidDevice, &mut p));
    assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), "invalid device ordinal");
    assert_eq!(unsafe { hipDrvGetErrorString(12345, &mut p) }, hipErrorInvalidValue);
    assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), "unknown error");
    ok!(hipDrvGetErrorString(hipErrorUnknown, &mut p));
    assert_eq!(unsafe { hipDrvGetErrorName(12345, &mut p) }, hipErrorInvalidValue);
    assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), "hipErrorUnknown");
}

#[test]
fn event_flags_as_amd() {
    let Some(_g) = device() else { return };
    let mut e: hipEvent_t = null_mut();
    for ok in [0, hipEventBlockingSync, hipEventDisableTiming, hipEventInterprocess | hipEventDisableTiming] {
        ok!(hipEventCreateWithFlags(&mut e, ok));
        ok!(hipEventDestroy(e));
    }
    for release in [hipEventReleaseToDevice, hipEventReleaseToSystem, hipEventDisableSystemFence] {
        ok!(hipEventCreateWithFlags(&mut e, release | hipEventDisableTiming));
        ok!(hipEventRecord(e, null_mut()));
        ok!(hipEventSynchronize(e));
        ok!(hipEventDestroy(e));
    }
    for bad in [hipEventInterprocess, hipEventReleaseToDevice | hipEventReleaseToSystem, 0x100] {
        assert_eq!(unsafe { hipEventCreateWithFlags(&mut e, bad) }, hipErrorInvalidValue, "flags {bad:#x}");
    }
}

#[test]
fn host_allocation_flags() {
    let Some(_g) = device() else { return };
    let mut p = null_mut();
    for bad in [hipHostMallocCoherent | hipHostMallocNonCoherent, hipHostMallocUncached | hipHostMallocCoherent] {
        assert_eq!(unsafe { hipHostMalloc(&mut p, 64, bad) }, hipErrorInvalidValue);
    }
    assert_eq!(unsafe { hipHostAlloc(&mut p, 64, hipHostMallocCoherent) }, hipErrorInvalidValue);
    ok!(hipHostMalloc(&mut p, 0, 0));
    assert!(p.is_null());
    let flags = hipHostMallocMapped | hipHostMallocWriteCombined | hipHostMallocNonCoherent;
    ok!(hipHostMalloc(&mut p, 4096, flags));
    let mut got = 0;
    ok!(hipHostGetFlags(&mut got, p.cast::<u8>().wrapping_add(100).cast()));
    assert_eq!(got, flags);
    // Plain cached host memory: the host reads what it wrote.
    unsafe { p.cast::<u32>().write(5) };
    assert_eq!(unsafe { p.cast::<u32>().read() }, 5);
    let mut mode = 9u32;
    ok!(hipMemRangeGetAttribute((&raw mut mode).cast(), 4, hipMemRangeAttributeCoherencyMode, p, 64));
    assert_eq!(mode, hipMemRangeCoherencyModeCoarseGrain);
    ok!(hipHostFree(p));
}

#[test]
fn coarse_grain_advice() {
    let Some(_g) = device() else { return };
    let mode = |p: *mut c_void, n| {
        let mut m = 9u32;
        ok!(hipMemRangeGetAttribute((&raw mut m).cast(), 4, hipMemRangeAttributeCoherencyMode, p, n));
        m
    };
    let mut m = null_mut();
    ok!(hipMallocManaged(&mut m, 1 << 16, hipMemAttachGlobal));
    assert_eq!(mode(m, 1 << 16), hipMemRangeCoherencyModeFineGrain);
    ok!(hipMemAdvise(m, 1 << 12, hipMemAdviseSetCoarseGrain, 0));
    assert_eq!(mode(m, 1 << 12), hipMemRangeCoherencyModeCoarseGrain);
    assert_eq!(mode(m, 1 << 16), hipMemRangeCoherencyModeIndeterminate);
    ok!(hipMemAdvise(m, 1 << 16, hipMemAdviseUnsetCoarseGrain, 0));
    assert_eq!(mode(m, 1 << 16), hipMemRangeCoherencyModeFineGrain);
    let mut d = null_mut();
    ok!(hipMalloc(&mut d, 4096));
    assert_eq!(mode(d, 4096), hipMemRangeCoherencyModeCoarseGrain);
    assert_eq!(unsafe { hipMemAdvise(d, 4096, hipMemAdviseSetCoarseGrain, 0) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipMemAdvise(m, 0, hipMemAdviseSetCoarseGrain, 0) }, hipErrorInvalidValue);
    ok!(hipFree(d));
    ok!(hipFree(m));
}

#[test]
fn stream_priorities_and_device_flags() {
    let Some(_g) = device() else { return };
    let (mut least, mut greatest) = (9, 9);
    ok!(hipDeviceGetStreamPriorityRange(&mut least, &mut greatest));
    assert_eq!((least, greatest), (1, -1));
    for (asked, got) in [(-5, -1), (-1, -1), (0, 0), (1, 1), (7, 1)] {
        let mut s: hipStream_t = null_mut();
        ok!(hipStreamCreateWithPriority(&mut s, 0, asked));
        let mut p = 9;
        ok!(hipStreamGetPriority(s, &mut p));
        assert_eq!(p, got, "asked {asked}");
        ok!(hipStreamDestroy(s));
    }
    let mut p = 9;
    ok!(hipStreamGetPriority(null_mut(), &mut p));
    assert_eq!(p, 0);
    let mut s: hipStream_t = null_mut();
    assert_eq!(unsafe { hipStreamCreateWithFlags(&mut s, 2) }, hipErrorInvalidValue);
    let mut f = 0;
    ok!(hipGetDeviceFlags(&mut f));
    assert_eq!(f, hipDeviceScheduleSpin);
    assert_eq!(unsafe { hipSetDeviceFlags(hipDeviceScheduleSpin | hipDeviceScheduleYield) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipSetDeviceFlags(0x100) }, hipErrorInvalidValue);
    ok!(hipSetDeviceFlags(hipDeviceScheduleBlockingSync | hipDeviceMapHost));
    ok!(hipGetDeviceFlags(&mut f));
    assert_eq!(f, hipDeviceScheduleBlockingSync);
    ok!(hipSetDeviceFlags(hipDeviceScheduleSpin));
    assert_eq!(unsafe { hipDevicePrimaryCtxSetFlags(0, 0) }, hipErrorContextAlreadyInUse);
    assert_eq!(unsafe { hipDevicePrimaryCtxSetFlags(99, 0) }, hipErrorInvalidDevice);
    ok!(hipDevicePrimaryCtxReset(99));
}

#[test]
fn links_and_device_choice() {
    let Some(_g) = device() else { return };
    let (mut t, mut h) = (0u32, 0u32);
    assert_eq!(unsafe { hipExtGetLinkTypeAndHopCount(0, 0, &mut t, &mut h) }, hipErrorInvalidValue);
    let mut n = 0;
    ok!(hipGetDeviceCount(&mut n));
    assert_eq!(unsafe { hipExtGetLinkTypeAndHopCount(0, n, &mut t, &mut h) }, hipErrorInvalidDevice);
    let mut prop = hipDeviceProp_tR0600::default();
    let mut dev = 9;
    ok!(hipChooseDeviceR0600(&mut dev, &prop));
    assert_eq!(dev, 0);
    prop.major = 1;
    prop.warpSize = 32;
    ok!(hipChooseDeviceR0600(&mut dev, &prop));
    assert_eq!(dev, 0);
    // No device has this much memory: none matches, so device 0.
    prop.totalGlobalMem = usize::MAX;
    ok!(hipChooseDeviceR0600(&mut dev, &prop));
    assert_eq!(dev, 0);
}

#[test]
fn function_attributes_as_amd() {
    let Some(_g) = device() else { return };
    let f = function("add_one");
    let mut a = hipFuncAttributes::default();
    ok!(hipFuncGetAttributes(&mut a, f.cast()));
    assert!(a.numRegs > 0 && a.numRegs <= 512, "numRegs {}", a.numRegs);
    assert_eq!(a.constSizeBytes, usize::MAX);
    let max = a.maxDynamicSharedSizeBytes;
    assert_eq!(
        unsafe { hipFuncSetAttribute(f.cast(), hipFuncAttributeMaxDynamicSharedMemorySize, max + 1) },
        hipErrorInvalidValue
    );
    ok!(hipFuncSetAttribute(f.cast(), hipFuncAttributeMaxDynamicSharedMemorySize, 1024));
    ok!(hipFuncGetAttributes(&mut a, f.cast()));
    assert_eq!(a.maxDynamicSharedSizeBytes, 1024);
    ok!(hipFuncSetAttribute(f.cast(), hipFuncAttributeMaxDynamicSharedMemorySize, max));
    assert_eq!(
        unsafe { hipFuncSetAttribute(f.cast(), hipFuncAttributePreferredSharedMemoryCarveout, 101) },
        hipErrorInvalidValue
    );
    assert_eq!(unsafe { hipFuncSetAttribute(f.cast(), 11, 0) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipFuncSetAttribute(null(), 0, 0) }, hipErrorInvalidDeviceFunction);
    assert_eq!(unsafe { hipFuncSetCacheConfig(f.cast(), 4) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipFuncSetSharedMemConfig(f.cast(), 3) }, hipErrorInvalidValue);
    // Launch attributes: none, a set cooperative one, else refused.
    let mut n = 64i32;
    let (mut x, mut y) = (upload(&[1f32; 64]), upload(&[0f32; 64]));
    let mut args = [arg(&mut y), arg(&mut x), arg(&mut n)];
    let mut attr = hipLaunchAttribute { id: hipLaunchAttributePriority, ..Default::default() };
    let config = HIP_LAUNCH_CONFIG {
        gridDimX: 1,
        gridDimY: 1,
        gridDimZ: 1,
        blockDimX: 64,
        blockDimY: 1,
        blockDimZ: 1,
        sharedMemBytes: 0,
        hStream: null_mut(),
        attrs: &mut attr,
        numAttrs: 1,
    };
    assert_eq!(
        unsafe { hipDrvLaunchKernelEx(&config, f, args.as_mut_ptr(), null_mut()) },
        hipErrorInvalidConfiguration
    );
    let config0 = HIP_LAUNCH_CONFIG { numAttrs: 0, ..config };
    ok!(hipDrvLaunchKernelEx(&config0, f, args.as_mut_ptr(), null_mut()));
    ok!(hipDeviceSynchronize());
    let got: Vec<f32> = download(y, 64);
    assert!(got.iter().all(|&v| v == 2.0));
}

#[test]
fn captured_nodes_read_back() {
    let Some(_g) = device() else { return };
    let f = function("add_one");
    let n = 64usize;
    let (mut x, mut y) = (upload(&vec![1f32; n]), upload(&vec![0f32; n]));
    let host = vec![3f32; n];
    let mut count = n as i32;
    let mut s: hipStream_t = null_mut();
    ok!(hipStreamCreateWithFlags(&mut s, hipStreamNonBlocking));
    ok!(hipStreamBeginCapture(s, hipStreamCaptureModeThreadLocal));
    ok!(hipMemcpyAsync(x, host.as_ptr().cast(), 4 * n, hipMemcpyHostToDevice, s));
    let mut args = [arg(&mut y), arg(&mut x), arg(&mut count)];
    ok!(hipModuleLaunchKernel(f, 1, 1, 1, 64, 1, 1, 0, s, args.as_mut_ptr(), null_mut()));
    let mut graph: hipGraph_t = null_mut();
    ok!(hipStreamEndCapture(s, &mut graph));
    let mut nodes = [null_mut(); 2];
    let mut k = 2;
    ok!(hipGraphGetNodes(graph, nodes.as_mut_ptr(), &mut k));
    let mut kinds = 0;
    for node in nodes {
        let mut t = 0;
        ok!(hipGraphNodeGetType(node, &mut t));
        if t == hipGraphNodeTypeKernel {
            let mut p = hipKernelNodeParams::default();
            ok!(hipGraphKernelNodeGetParams(node, &mut p));
            assert_eq!(p.func, f.cast());
            assert_eq!((p.gridDim.x, p.blockDim.x), (1, 64));
            // The arguments as the launch gave them.
            let args = unsafe { std::slice::from_raw_parts(p.kernelParams, 3) };
            assert_eq!(unsafe { args[0].cast::<*mut c_void>().read() }, y);
            assert_eq!(unsafe { args[2].cast::<i32>().read() }, 64);
            kinds |= 1;
        } else if t == hipGraphNodeTypeMemcpy {
            let mut p = hipMemcpy3DParms::default();
            ok!(hipGraphMemcpyNodeGetParams(node, &mut p));
            assert_eq!((p.extent.width, p.extent.height, p.extent.depth), (4 * n, 1, 1));
            assert_eq!((p.dstPtr.ptr, p.srcPtr.ptr), (x, host.as_ptr() as *mut c_void));
            kinds |= 2;
        }
    }
    assert_eq!(kinds, 3);
    // Generic parameters: memory allocation and free nodes are not supported, as in CLR.
    let mut gp = hipGraphNodeParams { type_: hipGraphNodeTypeMemFree, ..Default::default() };
    assert_eq!(unsafe { hipGraphNodeSetParams(nodes[0], &mut gp) }, hipErrorNotSupported);
    gp.type_ = hipGraphNodeTypeHost;
    assert_eq!(unsafe { hipGraphNodeSetParams(nodes[0], &mut gp) }, hipErrorInvalidValue);
    ok!(hipGraphDestroy(graph));
    ok!(hipStreamDestroy(s));
    ok!(hipFree(x));
    ok!(hipFree(y));
}

/// hipDeviceReset frees the device's allocations, destroys its streams and pools, and leaves it usable.
#[test]
fn device_reset_releases() {
    let Some(_g) = device() else { return };
    let mut free0 = 0;
    let mut total = 0;
    ok!(hipMemGetInfo(&mut free0, &mut total));
    let mut p = null_mut();
    ok!(hipMalloc(&mut p, 256 << 20));
    let mut s: hipStream_t = null_mut();
    ok!(hipStreamCreate(&mut s));
    let mut free1 = 0;
    ok!(hipMemGetInfo(&mut free1, &mut total));
    assert!(free1 + (200 << 20) < free0);
    ok!(hipDeviceReset());
    let mut free2 = 0;
    ok!(hipMemGetInfo(&mut free2, &mut total));
    assert!(free2 > free1 + (200 << 20), "{free0} {free1} {free2}");
    // The stream is gone (CUDA may reuse its address, so only that destroying it again is not needed).
    assert_eq!(unsafe { hipFree(p) }, hipErrorInvalidValue);
    unsafe { hipGetLastError() };
    // The device runs work as before.
    let mut q = null_mut();
    ok!(hipMalloc(&mut q, 64));
    ok!(hipMemset(q, 1, 64));
    ok!(hipDeviceSynchronize());
    ok!(hipFree(q));
}

unsafe extern "C" {
    fn amd_dbgapi_get_build_id() -> usize;
    fn amd_dbgapi_get_build_name() -> *const std::ffi::c_char;
    fn amd_dbgapi_get_git_hash() -> *const std::ffi::c_char;
}

/// The debugger's identification of the runtime is ROCm 7.2.4's (`hip_version.h`).
#[test]
fn debugger_build_identification() {
    unsafe {
        assert_eq!(amd_dbgapi_get_build_id(), 0);
        assert_eq!(std::ffi::CStr::from_ptr(amd_dbgapi_get_build_name()), c"");
        assert_eq!(std::ffi::CStr::from_ptr(amd_dbgapi_get_git_hash()), c"97f5574fe2");
    }
}

/// Relocations to symbols, as ROCr's loader applies them (`R_AMDGPU_ABS64`: a table of pointers to a global, and the
/// kernel's own reference to the table, tests/data/kernels/relocs.hip).
#[test]
fn symbol_relocations_are_applied() {
    let Some(_g) = device() else { return };
    let co: &[u8] = if gfx1250() {
        include_bytes!("../data/gfx1250/relocs.co")
    } else {
        include_bytes!("../data/gfx950/relocs.co")
    };
    let f = function_in(co, "read_table");
    let mut out = upload(&[0i32; 2]);
    run(f, [1, 1, 1], [1, 1, 1], &mut [arg(&mut out)]);
    assert_eq!(download::<i32>(out, 2), [2, 4]);
}

/// Texture functions check their arguments as AMD's runtime does, then refuse: these devices have no image support.
#[test]
fn texture_functions_check_then_refuse() {
    let Some(_g) = device() else { return };
    use amdhip64::{
        hipBindTexture, hipCreateTextureObject, hipGetTextureAlignmentOffset, hipTexObjectCreate, hipTexRefSetArray,
        hipTexRefSetFilterMode,
    };
    let mut tex: textureReference = unsafe { std::mem::zeroed() };
    let mut object = null_mut();
    unsafe {
        assert_eq!(hipCreateTextureObject(&mut object, null(), null(), null()), hipErrorNotSupported);
        assert_eq!(hipTexRefSetFilterMode(null_mut(), 0), hipErrorInvalidValue);
        assert_eq!(hipTexRefSetFilterMode(&mut tex, 0), hipErrorNotSupported);
        assert_eq!(hipGetTextureAlignmentOffset(null_mut(), null()), hipErrorInvalidTexture);
        let array = 8usize as hipArray_const_t;
        assert_eq!(hipTexRefSetArray(&mut tex, array, 0), hipErrorInvalidValue);
        assert_eq!(hipTexRefSetArray(&mut tex, array, 1), hipErrorNotFound);
        let desc = hipChannelFormatDesc::default();
        let mut offset = 0;
        assert_eq!(hipBindTexture(&mut offset, &tex, 8usize as *const c_void, &desc, 4), hipErrorInvalidSymbol);
        let mut resource: HIP_RESOURCE_DESC = std::mem::zeroed();
        resource.resType = HIP_RESOURCE_TYPE_PITCH2D;
        let texture: HIP_TEXTURE_DESC = std::mem::zeroed();
        assert_eq!(hipTexObjectCreate(&mut object, &resource, &texture, null()), hipSuccess);
        resource.res.pitch2D.width = 4;
        resource.res.pitch2D.height = 4;
        assert_eq!(hipTexObjectCreate(&mut object, &resource, &texture, null()), hipErrorNotSupported);
    }
}

/// Libraries refuse JIT options and missing files with `hipErrorInvalidValue`, as AMD's runtime does.
#[test]
fn library_loads_refuse_jit_options() {
    let Some(_g) = device() else { return };
    use amdhip64::{hipLibraryGetKernel, hipLibraryLoadData, hipLibraryLoadFromFile, hipLibraryUnload};
    let image: &'static [u8] = Box::leak(basic().to_vec().into_boxed_slice());
    let mut library = null_mut();
    let none = null_mut();
    unsafe {
        let mut option = hipJitOption::default();
        let load = |library: &mut hipLibrary_t, options: *mut hipJitOption, n| {
            hipLibraryLoadData(library, image.as_ptr().cast(), options, null_mut(), n, none, null_mut(), 0)
        };
        assert_eq!(load(&mut library, &mut option, 1), hipErrorInvalidValue);
        let missing = c"/nonexistent/zlocm.co";
        let r = hipLibraryLoadFromFile(&mut library, missing.as_ptr(), null_mut(), null_mut(), 0, none, null_mut(), 0);
        assert_eq!(r, hipErrorInvalidValue);
        assert_eq!(load(&mut library, null_mut(), 0), hipSuccess);
        let mut kernel = null_mut();
        assert_eq!(hipLibraryGetKernel(&mut kernel, library, null()), hipErrorInvalidValue);
        assert_eq!(hipLibraryGetKernel(&mut kernel, library, c"add_one".as_ptr()), hipSuccess);
        assert_eq!(hipLibraryUnload(library), hipSuccess);
    }
}

/// The compute units each of `blocks` workgroups of `smid` (tests/data/kernels/system.hip) ran on, launched on `stream`.
/// The copy back is on the null stream, which waits for a blocking stream's work.
fn units_used(f: hipFunction_t, stream: hipStream_t, blocks: u32) -> std::collections::BTreeSet<u32> {
    let mut out = upload(&vec![u32::MAX; blocks as usize]);
    let mut args = [arg(&mut out)];
    ok!(hipModuleLaunchKernel(f, blocks, 1, 1, 64, 1, 1, 0, stream, args.as_mut_ptr(), null_mut()));
    download::<u32>(out, blocks as usize).into_iter().collect()
}

/// CU-masked streams check their arguments and report their masks as AMD's runtime does, and run their kernels on
/// a part of the device that grows with the mask: disjoint masks on disjoint parts.
#[test]
fn cu_masked_streams_run_on_partitions() {
    let Some(_g) = device() else { return };
    if gfx1250() {
        return;
    }
    use amdhip64::{hipDeviceGetAttribute, hipExtStreamCreateWithCUMask, hipExtStreamGetCUMask};
    let mut cus = 0;
    ok!(hipDeviceGetAttribute(&mut cus, hipDeviceAttributeMultiprocessorCount, 0));
    let cus = cus as usize;
    let words = cus.div_ceil(32);
    let every: Vec<u32> =
        (0..words).map(|w| if (w + 1) * 32 <= cus { u32::MAX } else { (1 << (cus % 32)) - 1 }).collect();
    let quarter = |first: usize| {
        let mut m = vec![0u32; words];
        for cu in first..first + cus / 4 {
            m[cu / 32] |= 1 << (cu % 32);
        }
        m
    };
    let (low, high) = (quarter(0), quarter(cus - cus / 4));
    let mut s: hipStream_t = null_mut();
    let mut got = vec![0u32; words];
    unsafe {
        assert_eq!(hipExtStreamCreateWithCUMask(null_mut(), 1, low.as_ptr()), hipErrorInvalidHandle);
        assert_eq!(hipExtStreamCreateWithCUMask(&mut s, 0, low.as_ptr()), hipErrorInvalidValue);
        assert_eq!(hipExtStreamCreateWithCUMask(&mut s, 1, null()), hipErrorInvalidValue);
        assert_eq!(hipExtStreamGetCUMask(null_mut(), words as u32, null_mut()), hipErrorInvalidValue);
        assert_eq!(hipExtStreamGetCUMask(null_mut(), words as u32 - 1, got.as_mut_ptr()), hipErrorInvalidValue);
    }
    ok!(hipExtStreamGetCUMask(null_mut(), words as u32, got.as_mut_ptr()));
    assert_eq!(got, every);
    let mut plain = null_mut();
    ok!(hipStreamCreate(&mut plain));
    ok!(hipExtStreamGetCUMask(plain, words as u32, got.as_mut_ptr()));
    assert_eq!(got, every);

    let (mut a, mut b) = (null_mut(), null_mut());
    ok!(hipExtStreamCreateWithCUMask(&mut a, words as u32, low.as_ptr()));
    ok!(hipExtStreamCreateWithCUMask(&mut b, words as u32, high.as_ptr()));
    ok!(hipExtStreamGetCUMask(a, words as u32, got.as_mut_ptr()));
    assert_eq!(got, low);
    let mut priority = 7;
    ok!(hipStreamGetPriority(a, &mut priority));
    assert_eq!(priority, 0);

    let f = function_in(include_bytes!("../data/gfx950/system.co"), "smid");
    let blocks = 8192;
    let all = units_used(f, plain, blocks);
    let (on_a, on_b) = (units_used(f, a, blocks), units_used(f, b, blocks));
    assert!(!all.contains(&u32::MAX) && !on_a.contains(&u32::MAX) && !on_b.contains(&u32::MAX));
    // A quarter of the CUs, rounded up to whole SM groups, is well under half of the device.
    assert!(on_a.len() * 2 <= all.len(), "{} of {} units", on_a.len(), all.len());
    assert!(on_b.len() * 2 <= all.len(), "{} of {} units", on_b.len(), all.len());
    assert!(on_a.is_disjoint(&on_b), "{on_a:?} {on_b:?}");
    // A graph captured on `a` runs on the partition of the stream it is launched on, as AMD's runs on that queue.
    let graph_units = |on: hipStream_t| {
        use amdhip64::{hipGraphExecDestroy, hipGraphInstantiate, hipGraphLaunch};
        let mut out = upload(&vec![u32::MAX; blocks as usize]);
        let mut args = [arg(&mut out)];
        let (mut g, mut exec) = (null_mut(), null_mut());
        ok!(hipStreamBeginCapture(a, hipStreamCaptureModeGlobal));
        ok!(hipModuleLaunchKernel(f, blocks, 1, 1, 64, 1, 1, 0, a, args.as_mut_ptr(), null_mut()));
        ok!(hipStreamEndCapture(a, &mut g));
        ok!(hipGraphInstantiate(&mut exec, g, null_mut(), null_mut(), 0));
        ok!(hipGraphLaunch(exec, on));
        let used: std::collections::BTreeSet<u32> = download::<u32>(out, blocks as usize).into_iter().collect();
        ok!(hipGraphExecDestroy(exec));
        ok!(hipGraphDestroy(g));
        used
    };
    let (graph_b, graph_plain) = (graph_units(b), graph_units(plain));
    assert!(graph_b.is_subset(&on_b) && graph_b.is_disjoint(&on_a), "{graph_b:?} {on_b:?}");
    assert!(graph_plain.len() > on_a.len().max(on_b.len()), "{} units", graph_plain.len());
    // A child graph set on an execution after it ran on `b` runs there too.
    {
        use amdhip64::{
            hipGraphAddChildGraphNode, hipGraphCreate, hipGraphExecChildGraphNodeSetParams, hipGraphExecDestroy,
            hipGraphInstantiate, hipGraphLaunch,
        };
        let captured = |out: &mut hipDeviceptr_t| {
            let mut args = [arg(out)];
            let mut g = null_mut();
            ok!(hipStreamBeginCapture(a, hipStreamCaptureModeGlobal));
            ok!(hipModuleLaunchKernel(f, blocks, 1, 1, 64, 1, 1, 0, a, args.as_mut_ptr(), null_mut()));
            ok!(hipStreamEndCapture(a, &mut g));
            g
        };
        let (mut first, mut second) =
            (upload(&vec![u32::MAX; blocks as usize]), upload(&vec![u32::MAX; blocks as usize]));
        let (one, two) = (captured(&mut first), captured(&mut second));
        let (mut parent, mut node, mut exec) = (null_mut(), null_mut(), null_mut());
        ok!(hipGraphCreate(&mut parent, 0));
        ok!(hipGraphAddChildGraphNode(&mut node, parent, null(), 0, one));
        ok!(hipGraphInstantiate(&mut exec, parent, null_mut(), null_mut(), 0));
        ok!(hipGraphLaunch(exec, b));
        ok!(hipStreamSynchronize(b));
        let used: std::collections::BTreeSet<u32> = download::<u32>(first, blocks as usize).into_iter().collect();
        assert!(used.is_subset(&on_b) && used.is_disjoint(&on_a), "{used:?} {on_b:?}");
        ok!(hipGraphExecChildGraphNodeSetParams(exec, node, two));
        ok!(hipGraphLaunch(exec, b));
        let used: std::collections::BTreeSet<u32> = download::<u32>(second, blocks as usize).into_iter().collect();
        assert!(used.is_subset(&on_b) && used.is_disjoint(&on_a), "{used:?} {on_b:?}");
        ok!(hipGraphExecDestroy(exec));
        for g in [parent, one, two] {
            ok!(hipGraphDestroy(g));
        }
    }
    // Launches of one execution stay in order, as CUDA and CLR order them, though each stream's partition runs one
    // made of it: the launch on `b` waits for the one on `a`, held back by a wait on the host's flag.
    {
        use amdhip64::{
            hipGraphExecDestroy, hipGraphInstantiate, hipGraphLaunch, hipStreamQuery, hipStreamWaitValue32,
        };
        let mut out = upload(&vec![u32::MAX; blocks as usize]);
        let mut args = [arg(&mut out)];
        let (mut g, mut exec, mut flag) = (null_mut(), null_mut(), null_mut());
        ok!(hipStreamBeginCapture(plain, hipStreamCaptureModeGlobal));
        ok!(hipModuleLaunchKernel(f, blocks, 1, 1, 64, 1, 1, 0, plain, args.as_mut_ptr(), null_mut()));
        ok!(hipStreamEndCapture(plain, &mut g));
        ok!(hipGraphInstantiate(&mut exec, g, null_mut(), null_mut(), 0));
        ok!(hipHostMalloc(&mut flag, 4, 0));
        let held = unsafe { &*(flag as *const std::sync::atomic::AtomicU32) };
        held.store(0, std::sync::atomic::Ordering::SeqCst);
        ok!(hipStreamWaitValue32(a, flag, 1, hipStreamWaitValueEq, u32::MAX));
        ok!(hipGraphLaunch(exec, a));
        ok!(hipGraphLaunch(exec, b));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(unsafe { hipStreamQuery(b) }, hipErrorNotReady);
        held.store(1, std::sync::atomic::Ordering::SeqCst);
        ok!(hipStreamSynchronize(b));
        assert_eq!(unsafe { hipStreamQuery(a) }, hipSuccess);
        let used: std::collections::BTreeSet<u32> = download::<u32>(out, blocks as usize).into_iter().collect();
        assert!(used.is_subset(&on_b), "{used:?} {on_b:?}");
        ok!(hipGraphExecDestroy(exec));
        ok!(hipGraphDestroy(g));
        ok!(hipHostFree(flag));
    }
    // A graph with memory nodes runs on the partition too: its allocation is captured on `a`, launched on `b`.
    {
        use amdhip64::{hipFreeAsync, hipGraphExecDestroy, hipGraphInstantiate, hipGraphLaunch, hipMallocAsync};
        let bytes = blocks as usize * 4;
        let (mut g, mut exec, mut p, mut out) = (null_mut(), null_mut(), null_mut(), null_mut());
        ok!(hipMalloc(&mut out, bytes));
        ok!(hipStreamBeginCapture(a, hipStreamCaptureModeGlobal));
        ok!(hipMallocAsync(&mut p, bytes, a));
        let mut args = [arg(&mut p)];
        ok!(hipModuleLaunchKernel(f, blocks, 1, 1, 64, 1, 1, 0, a, args.as_mut_ptr(), null_mut()));
        ok!(hipMemcpyAsync(out, p, bytes, hipMemcpyDeviceToDevice, a));
        ok!(hipFreeAsync(p, a));
        ok!(hipStreamEndCapture(a, &mut g));
        ok!(hipGraphInstantiate(&mut exec, g, null_mut(), null_mut(), 0));
        ok!(hipGraphLaunch(exec, b));
        ok!(hipStreamSynchronize(b));
        let used: std::collections::BTreeSet<u32> = download::<u32>(out, blocks as usize).into_iter().collect();
        assert!(used.is_subset(&on_b) && used.is_disjoint(&on_a), "{used:?} {on_b:?}");
        ok!(hipGraphExecDestroy(exec));
        ok!(hipGraphDestroy(g));
        ok!(amdhip64::hipDeviceGraphMemTrim(0));
    }
    for s in [plain, a, b] {
        ok!(hipStreamDestroy(s));
    }
}

/// Fine-grained memory is coherent between the host and the device while a kernel runs, as AMD's fine-grained pool
/// is: the host's atomic increments and a kernel's system-scope ones, to the same 64-bit counter at once, are all
/// counted (`count_system` of tests/data/kernels/system.hip).
#[test]
fn fine_grained_memory_is_coherent_with_the_host() {
    let Some(_g) = device() else { return };
    if gfx1250() {
        return;
    }
    use amdhip64::{hipExtMallocWithFlags, hipStreamQuery};
    use std::sync::atomic::{AtomicU64, Ordering};
    let f = function_in(include_bytes!("../data/gfx950/system.co"), "count_system");
    let (blocks, threads, mut n) = (16u32, 64u32, 2000i32);
    for flags in [hipDeviceMallocFinegrained, hipMallocSignalMemory, hipDeviceMallocUncached] {
        let mut counter = null_mut();
        ok!(hipExtMallocWithFlags(&mut counter, 8, flags));
        let c = unsafe { &*(counter as *const AtomicU64) };
        c.store(0, Ordering::SeqCst);
        let mut args = [arg(&mut counter), arg(&mut n)];
        let mut s = null_mut();
        ok!(hipStreamCreateWithFlags(&mut s, hipStreamNonBlocking));
        ok!(hipModuleLaunchKernel(f, blocks, 1, 1, threads, 1, 1, 0, s, args.as_mut_ptr(), null_mut()));
        let mut host = 0u64;
        while unsafe { hipStreamQuery(s) } == hipErrorNotReady || host < 1000 {
            c.fetch_add(1, Ordering::SeqCst);
            host += 1;
        }
        ok!(hipStreamSynchronize(s));
        let device = (blocks * threads) as u64 * n as u64;
        assert_eq!(c.load(Ordering::SeqCst), device + host, "flags {flags:#x}");
        ok!(hipStreamDestroy(s));
        ok!(hipFree(counter));
    }
}

/// Runs `test` again in a child process with `ZLOCM_ARCH=gfx950` and `ROC_GLOBAL_CU_MASK` as `mask`; true in the
/// child.
fn in_child_with_global_mask(test: &str, mask: &str) -> bool {
    const CHILD: &str = "ZLOCM_SEMANTICS_TEST_CHILD";
    if std::env::var(CHILD).is_ok_and(|t| t == test) {
        return true;
    }
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args([test, "--exact", "--nocapture", "--test-threads=1"]).env(CHILD, test);
    cmd.env("ZLOCM_ARCH", "gfx950").env("ROC_GLOBAL_CU_MASK", mask);
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && text.contains("1 passed"), "{test} in a child: {text}");
    false
}

/// `ROC_GLOBAL_CU_MASK` masks every stream and leaves the device reporting the CUs it leaves, as AMD's runtime
/// applies it: the null stream's kernels run on the lower half of the device, a stream's own mask is and'ed with it
/// (and gives way to it when that leaves none), and a stream's mask reads back as CLR reads it (nothing written).
#[test]
fn global_cu_mask_masks_every_stream() {
    if gfx1250() || !have_device() {
        return;
    }
    // gfx950's 256 CUs: the lower 128.
    let mask = format!("0x{}{}", "0".repeat(32), "f".repeat(32));
    if !in_child_with_global_mask("global_cu_mask_masks_every_stream", &mask) {
        return;
    }
    use amdhip64::{hipDeviceGetAttribute, hipExtStreamCreateWithCUMask, hipExtStreamGetCUMask};
    let (mut cus, mut physical) = (0, 0);
    ok!(hipDeviceGetAttribute(&mut cus, hipDeviceAttributeMultiprocessorCount, 0));
    ok!(hipDeviceGetAttribute(&mut physical, hipDeviceAttributePhysicalMultiProcessorCount, 0));
    assert_eq!((cus, physical), (128, 256));
    let mut got = [7u32; 8];
    ok!(hipExtStreamGetCUMask(null_mut(), 8, got.as_mut_ptr()));
    assert_eq!(got, [u32::MAX, u32::MAX, u32::MAX, u32::MAX, 0, 0, 0, 0]);
    let upper: Vec<u32> = (0..8).map(|w| if w >= 4 { u32::MAX } else { 0 }).collect();
    let quarter: Vec<u32> = (0..8).map(|w| if w < 2 { u32::MAX } else { 0 }).collect();
    let (mut plain, mut disjoint, mut inside) = (null_mut(), null_mut(), null_mut());
    ok!(hipStreamCreate(&mut plain));
    ok!(hipExtStreamCreateWithCUMask(&mut disjoint, 8, upper.as_ptr()));
    ok!(hipExtStreamCreateWithCUMask(&mut inside, 8, quarter.as_ptr()));
    let mut untouched = [7u32; 8];
    ok!(hipExtStreamGetCUMask(inside, 8, untouched.as_mut_ptr()));
    assert_eq!(untouched, [7; 8]);

    let f = function_in(include_bytes!("../data/gfx950/system.co"), "smid");
    let blocks = 8192;
    // The GPU's SMs: every HIP launch is masked now.
    let mut sms = 0;
    let d = zlocm_cuda::driver().unwrap();
    assert_eq!(unsafe { (d.cuDeviceGetAttribute)(&mut sms, 16, 0) }, 0);
    let on_null = units_used(f, null_mut(), blocks);
    let on_plain = units_used(f, plain, blocks);
    let on_disjoint = units_used(f, disjoint, blocks);
    let on_inside = units_used(f, inside, blocks);
    assert!(on_null.len() * 3 <= sms as usize * 2, "{} of {sms} SMs", on_null.len());
    assert!(on_plain.is_subset(&on_null) && on_disjoint.is_subset(&on_null), "{on_plain:?} {on_disjoint:?}");
    assert!(on_inside.is_subset(&on_null) && on_inside.len() < on_null.len(), "{on_inside:?} {on_null:?}");
    for s in [plain, disjoint, inside] {
        ok!(hipStreamDestroy(s));
    }

    // A reset and an external context switch must neither clear the mask nor leave a new stream in the
    // external context. Keep this inside the isolated, masked process.
    use amdhip64::{hipGetDevicePropertiesR0600, hipStreamGetDevice};
    let mut before = hipDeviceProp_tR0600::default();
    ok!(hipGetDevicePropertiesR0600(&mut before, 0));
    let (mut primary, mut external, mut current) = (null_mut(), null_mut(), null_mut());
    assert_eq!(unsafe { (d.cuCtxGetCurrent)(&mut primary) }, 0);
    assert_eq!(unsafe { (d.cuCtxCreate_v2)(&mut external, 0, 0) }, 0);
    ok!(hipDeviceReset());
    assert_eq!(unsafe { (d.cuCtxGetCurrent)(&mut current) }, 0);
    assert_eq!(current, primary);
    let mut after = hipDeviceProp_tR0600::default();
    ok!(hipGetDevicePropertiesR0600(&mut after, 0));
    assert_eq!((before.multiProcessorCount, after.multiProcessorCount), (128, 128));
    assert_eq!(before.gcnArchName, after.gcnArchName);
    assert_eq!(unsafe { (d.cuCtxSetCurrent)(external) }, 0);
    let mut stream = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));
    let mut device = -1;
    ok!(hipStreamGetDevice(stream, &mut device));
    assert_eq!(device, 0);
    assert_eq!(unsafe { (d.cuCtxGetCurrent)(&mut current) }, 0);
    assert_eq!(current, primary);
    let on_reset = units_used(f, stream, blocks);
    assert!(!on_reset.is_empty() && on_reset.len() * 3 <= sms as usize * 2, "{} of {sms} SMs", on_reset.len());
    ok!(hipStreamDestroy(stream));
    assert_eq!(unsafe { (d.cuCtxDestroy_v2)(external) }, 0);
}

#[test]
fn rocr_cu_mask_limits_ordinary_hip_queues() {
    const CHILD: &str = "ZLOCM_TEST_HIP_HSA_CU_MASK";
    const TEST: &str = "rocr_cu_mask_limits_ordinary_hip_queues";
    if gfx1250() || !have_device() || zlocm_cuda::green().is_none() {
        return;
    }
    let Ok(mode) = std::env::var(CHILD) else {
        for mode in ["hsa", "skip", "both"] {
            let mut command = std::process::Command::new(std::env::current_exe().unwrap());
            command
                .args([TEST, "--exact", "--nocapture"])
                .env(CHILD, mode)
                .env("ZLOCM_ARCH", "gfx950")
                .env("HSA_CU_MASK", "0:64-95,128-159")
                .env("HSA_CU_MASK_SKIP_INIT", if mode == "skip" { "1" } else { "0" })
                .env_remove("ROC_GLOBAL_CU_MASK");
            if mode == "both" {
                // Add lower CUs to CLR's view that the HSA device mask still excludes.
                command.env("ROC_GLOBAL_CU_MASK", "0xffffffff00000000ffffffff00000000ffffffff");
            }
            assert!(command.status().unwrap().success(), "{mode}");
        }
        return;
    };
    use amdhip64::{hipDeviceGetAttribute, hipExtStreamCreateWithCUMask, hipExtStreamGetCUMask};
    let mut cus = 0;
    ok!(hipDeviceGetAttribute(&mut cus, hipDeviceAttributeMultiprocessorCount, 0));
    assert_eq!(cus, if mode == "both" { 96 } else { 256 });
    ok!(hipDeviceGetAttribute(&mut cus, hipDeviceAttributePhysicalMultiProcessorCount, 0));
    assert_eq!(cus, 256);
    let mut reported = [0; 8];
    ok!(hipExtStreamGetCUMask(null_mut(), 8, reported.as_mut_ptr()));
    let all = u32::MAX;
    assert_eq!(reported, if mode == "both" { [all, 0, all, 0, all, 0, 0, 0] } else { [all; 8] });

    let masked = |mask: [u32; 8]| {
        let mut stream = null_mut();
        ok!(hipExtStreamCreateWithCUMask(&mut stream, 8, mask.as_ptr()));
        stream
    };
    let left = masked([0, 0, all, all, 0, 0, 0, 0]);
    let right = masked([0, 0, 0, 0, all, all, 0, 0]);
    let exact = masked([0, 0, all, 0, 0, 0, 0, 0]);
    let mut plain = null_mut();
    ok!(hipStreamCreate(&mut plain));
    let kernel = function_in(include_bytes!("../data/gfx950/system.co"), "smid");
    let blocks = 8192;
    let a = units_used(kernel, left, blocks);
    let b = units_used(kernel, right, blocks);
    assert!(!a.contains(&u32::MAX) && !b.contains(&u32::MAX) && a.is_disjoint(&b));
    assert_eq!(units_used(kernel, exact, blocks), a);
    let allowed = a.union(&b).copied().collect();
    for stream in [null_mut(), plain] {
        let units = units_used(kernel, stream, blocks);
        if mode == "skip" {
            assert!(!units.contains(&u32::MAX) && units.len() > a.len() + b.len());
        } else {
            assert_eq!(units, allowed);
        }
    }
    if mode != "both" {
        let excluded = masked([all, 0, 0, 0, 0, 0, 0, 0]);
        let mut out = upload(&[u32::MAX]);
        let mut args = [arg(&mut out)];
        assert_eq!(
            unsafe { hipModuleLaunchKernel(kernel, 1, 1, 1, 64, 1, 1, 0, excluded, args.as_mut_ptr(), null_mut()) },
            hipErrorInvalidValue,
        );
        ok!(hipFree(out.cast()));
        ok!(hipStreamDestroy(excluded));
    }
    if mode == "hsa" {
        use amdhip64::{hipGraphExecDestroy, hipGraphInstantiate, hipGraphLaunch};
        let (mut graph, mut executable) = (null_mut(), null_mut());
        let mut out = upload(&vec![u32::MAX; blocks as usize]);
        let mut args = [arg(&mut out)];
        ok!(hipStreamBeginCapture(left, hipStreamCaptureModeGlobal));
        ok!(hipModuleLaunchKernel(kernel, blocks, 1, 1, 64, 1, 1, 0, left, args.as_mut_ptr(), null_mut()));
        ok!(hipStreamEndCapture(left, &mut graph));
        ok!(hipGraphInstantiate(&mut executable, graph, null_mut(), null_mut(), 0));
        ok!(hipGraphLaunch(executable, plain));
        assert_eq!(
            download::<u32>(out, blocks as usize).into_iter().collect::<std::collections::BTreeSet<_>>(),
            allowed
        );
        ok!(hipGraphExecDestroy(executable));
        ok!(hipGraphDestroy(graph));
    }
    for stream in [left, right, exact, plain] {
        ok!(hipStreamDestroy(stream));
    }
}

/// hipHostMalloc's coherent memory (no flags, the coherent and mapped flags) is host memory the host's atomics and
/// a kernel's system-scope ones reach atomically together, as AMD's fine-grained host memory is, and reads back as
/// host memory; the non-coherent flag gives pinned memory.
#[test]
fn coherent_host_memory_is_atomic_with_the_device() {
    let Some(_g) = device() else { return };
    if gfx1250() {
        return;
    }
    use amdhip64::{hipHostGetDevicePointer, hipPointerGetAttributes, hipStreamQuery};
    use std::sync::atomic::{AtomicU64, Ordering};
    let f = function_in(include_bytes!("../data/gfx950/system.co"), "count_system");
    let (blocks, threads, mut n) = (16u32, 64u32, 2000i32);
    for flags in [0, hipHostMallocCoherent, hipHostMallocMapped | hipHostMallocPortable, hipHostMallocNonCoherent] {
        let mut host = null_mut();
        ok!(hipHostMalloc(&mut host, 8, flags));
        let mut attrs = hipPointerAttribute_t::default();
        ok!(hipPointerGetAttributes(&mut attrs, host));
        assert_eq!((attrs.type_, attrs.isManaged), (hipMemoryTypeHost, 0), "flags {flags:#x}");
        assert_eq!(attrs.hostPointer, host);
        let mut counter = null_mut();
        ok!(hipHostGetDevicePointer(&mut counter, host, 0));
        assert_eq!(attrs.devicePointer, counter);
        if flags == hipHostMallocNonCoherent {
            ok!(hipHostFree(host));
            continue;
        }
        let c = unsafe { &*(host as *const AtomicU64) };
        c.store(0, Ordering::SeqCst);
        let mut args = [arg(&mut counter), arg(&mut n)];
        let mut s = null_mut();
        ok!(hipStreamCreateWithFlags(&mut s, hipStreamNonBlocking));
        ok!(hipModuleLaunchKernel(f, blocks, 1, 1, threads, 1, 1, 0, s, args.as_mut_ptr(), null_mut()));
        let mut on_host = 0u64;
        while unsafe { hipStreamQuery(s) } == hipErrorNotReady || on_host < 1000 {
            c.fetch_add(1, Ordering::SeqCst);
            on_host += 1;
        }
        assert_eq!(unsafe { hipStreamSynchronize(s) }, hipSuccess, "flags {flags:#x}");
        let device = (blocks * threads) as u64 * n as u64;
        assert_eq!(c.load(Ordering::SeqCst), device + on_host, "flags {flags:#x}");
        ok!(hipStreamDestroy(s));
        ok!(hipHostFree(host));
    }
}

/// Batches of stream memory operations on coherent host memory run, in order, as AMD's runtime runs them on any
/// memory (CLR hipStreamBatchMemOp): the batch waits for the host's flag before writing.
#[test]
fn batch_memory_operations_on_coherent_host_memory() {
    let Some(_g) = device() else { return };
    use amdhip64::{hipStreamBatchMemOp, hipStreamQuery};
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
    let mut p = null_mut();
    ok!(hipHostMalloc(&mut p, 64, 0));
    let flag = unsafe { &*(p as *const AtomicU32) };
    let word = unsafe { &*(p.byte_add(8) as *const AtomicU32) };
    let wide = unsafe { &*(p.byte_add(16) as *const AtomicU64) };
    flag.store(0, Ordering::SeqCst);
    word.store(0, Ordering::SeqCst);
    wide.store(0, Ordering::SeqCst);
    let op = |kind: hipStreamBatchMemOpType, at: usize, value: u64, flags: u32| {
        let mut o: hipStreamBatchMemOpParams = unsafe { std::mem::zeroed() };
        o.writeValue.operation = kind;
        o.writeValue.address = unsafe { p.byte_add(at) };
        o.writeValue.__bindgen_anon_1.value64 = value;
        o.writeValue.flags = flags;
        o
    };
    let mut reserved = [op(hipStreamMemOpBarrier, 0, 0, 0), op(hipStreamMemOpFlushRemoteWrites, 0, 0, 0)];
    for op in &mut reserved {
        assert_eq!(unsafe { hipStreamBatchMemOp(null_mut(), 1, op, 0) }, hipErrorInvalidValue);
    }
    let mut ops = [
        op(hipStreamMemOpWaitValue32, 0, 2, hipStreamWaitValueGte),
        op(hipStreamMemOpWriteValue32, 8, 7, 0),
        op(hipStreamMemOpWaitValue64, 16, 0, hipStreamWaitValueEq),
        op(hipStreamMemOpWriteValue64, 16, 1 << 40 | 9, 0),
    ];
    let mut s = null_mut();
    ok!(hipStreamCreateWithFlags(&mut s, hipStreamNonBlocking));
    ok!(hipStreamBatchMemOp(s, ops.len() as u32, ops.as_mut_ptr(), 0));
    flag.store(1, Ordering::SeqCst);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(unsafe { hipStreamQuery(s) }, hipErrorNotReady);
    assert_eq!((word.load(Ordering::SeqCst), wide.load(Ordering::SeqCst)), (0, 0));
    flag.store(2, Ordering::SeqCst);
    ok!(hipStreamSynchronize(s));
    assert_eq!((word.load(Ordering::SeqCst), wide.load(Ordering::SeqCst)), (7, 1 << 40 | 9));
    ok!(hipStreamDestroy(s));
    ok!(hipHostFree(p));
}

/// CUDA's cyclic comparison would pass both waits at zero. HIP compares both widths as unsigned words.
#[test]
fn batch_memory_unsigned_waits_on_device_memory() {
    let Some(_g) = device() else { return };
    use amdhip64::{hipStreamBatchMemOp, hipStreamQuery, hipStreamWriteValue32, hipStreamWriteValue64};
    use std::mem::MaybeUninit;

    // As in the HIP header example, initialize only the documented input fields.
    let init = |slot: &mut MaybeUninit<hipStreamBatchMemOpParams>, kind, address, value: u64, flags| unsafe {
        let op = slot.as_mut_ptr();
        (*op).writeValue.operation = kind;
        (*op).writeValue.address = address;
        (*op).writeValue.flags = flags;
        if kind == hipStreamMemOpWaitValue32 {
            (*op).writeValue.__bindgen_anon_1.value = value as u32;
        } else {
            (*op).writeValue.__bindgen_anon_1.value64 = value;
        }
    };
    let mut p = null_mut();
    ok!(hipMalloc(&mut p, 16));
    let out = unsafe { p.byte_add(8) };
    let mut waiting = null_mut();
    let mut control = null_mut();
    ok!(hipStreamCreateWithFlags(&mut waiting, hipStreamNonBlocking));
    ok!(hipStreamCreateWithFlags(&mut control, hipStreamNonBlocking));
    for (kind, target) in [(hipStreamMemOpWaitValue32, 0x8000_0010), (hipStreamMemOpWaitValue64, 0x8000_0000_0000_0010)]
    {
        ok!(hipStreamWriteValue64(control, p, 0, 0));
        ok!(hipStreamWriteValue64(control, out, 0, 0));
        ok!(hipStreamSynchronize(control));
        let mut ops = [MaybeUninit::uninit(); 2];
        init(&mut ops[0], kind, p, target, hipStreamWaitValueGte);
        init(&mut ops[1], hipStreamMemOpWriteValue64, out, 73, 0);
        let ops = ops.as_mut_ptr().cast();
        assert_eq!(unsafe { hipStreamBatchMemOp(waiting, 0, ops, 0) }, hipErrorInvalidValue);
        assert_eq!(unsafe { hipStreamBatchMemOp(waiting, 2, ops, 1) }, hipErrorInvalidValue);
        ok!(hipStreamBatchMemOp(waiting, 2, ops, 0));
        std::thread::sleep(std::time::Duration::from_millis(50));
        let pending = unsafe { hipStreamQuery(waiting) };
        if kind == hipStreamMemOpWaitValue32 {
            ok!(hipStreamWriteValue32(control, p, target as u32, 0));
        } else {
            ok!(hipStreamWriteValue64(control, p, target, 0));
        }
        ok!(hipStreamSynchronize(waiting));
        assert_eq!(pending, hipErrorNotReady, "width selected by batch operation {kind}");
        let mut wrote = 0u64;
        ok!(amdhip64::hipMemcpy((&raw mut wrote).cast(), out, 8, hipMemcpyDeviceToHost));
        assert_eq!(wrote, 73);
    }
    let mut ops = [MaybeUninit::uninit(); 256];
    for op in &mut ops {
        init(op, hipStreamMemOpWriteValue64, out, 82, 0);
    }
    ok!(hipStreamBatchMemOp(waiting, ops.len() as u32, ops.as_mut_ptr().cast(), 0));
    ok!(hipStreamSynchronize(waiting));
    let mut wrote = 0u64;
    ok!(amdhip64::hipMemcpy((&raw mut wrote).cast(), out, 8, hipMemcpyDeviceToHost));
    assert_eq!(wrote, 82);
    ok!(hipStreamDestroy(waiting));
    ok!(hipStreamDestroy(control));
    ok!(hipFree(p));
}

/// ROCm's extension flags add or subtract the operand atomically, including wrapping at the word width.
#[test]
fn stream_write_value_atomic_operands() {
    let Some(_g) = device() else { return };
    use amdhip64::{hipStreamWriteValue32, hipStreamWriteValue64};
    const INCREMENT: u32 = 0x1000;
    const DECREMENT: u32 = 0x1001;
    let mut s = null_mut();
    ok!(hipStreamCreateWithFlags(&mut s, hipStreamNonBlocking));
    for coherent in [false, true] {
        let mut p = null_mut();
        if coherent {
            ok!(hipHostMalloc(&mut p, 16, 0));
        } else {
            ok!(hipMalloc(&mut p, 16));
        }
        let q = unsafe { p.byte_add(8) };
        let initial = [0x189a_bcde_ffff_fffdu64, u64::MAX - 5];
        let add = 0x1234_0000_0000_000cu64;
        let sub = 0x2000_0000_0000_0000u64;
        ok!(hipStreamWriteValue64(s, p, initial[0], 0));
        ok!(hipStreamWriteValue64(s, q, initial[1], 0));
        ok!(hipStreamWriteValue32(s, p, 8, INCREMENT));
        ok!(hipStreamWriteValue32(s, p, 9, DECREMENT));
        ok!(hipStreamWriteValue64(s, q, add, INCREMENT));
        ok!(hipStreamWriteValue64(s, q, sub, DECREMENT));
        assert_eq!(unsafe { hipStreamWriteValue32(s, p, 0, 1) }, hipErrorInvalidValue);
        assert_eq!(unsafe { hipStreamWriteValue64(s, q, 0, 0x1002) }, hipErrorInvalidValue);
        ok!(hipStreamSynchronize(s));
        let want = [0x189a_bcde_ffff_fffcu64, initial[1].wrapping_add(add).wrapping_sub(sub)];
        let mut got = [0u64; 2];
        if coherent {
            got = unsafe { p.cast::<[u64; 2]>().read() };
            ok!(hipHostFree(p));
        } else {
            ok!(amdhip64::hipMemcpy(got.as_mut_ptr().cast(), p, 16, hipMemcpyDeviceToHost));
            ok!(hipFree(p));
        }
        assert_eq!(got, want, "coherent host memory {coherent}");
    }
    ok!(hipStreamDestroy(s));
}

/// A graph memory attribute of device 0.
fn graph_mem(attr: hipGraphMemAttributeType) -> u64 {
    let mut v = 0u64;
    ok!(amdhip64::hipDeviceGetGraphMemAttribute(0, attr, (&raw mut v).cast()));
    v
}

/// Graph memory nodes as CLR makes them (hip_graph.cpp, hip_graph_internal.hpp): the address is reserved when the
/// allocation node is made, a free node takes an allocation node's address once, a graph with memory nodes is
/// instantiated once (its clones are other graphs), a launch again while its allocations are not freed is refused
/// unless the execution frees them on launch, and the device's graph pool counts used and reserved memory, keeps
/// freed memory until trimmed and resets its high watermarks to 0 only.
#[test]
fn graph_memory_nodes_as_clr() {
    let Some(_g) = device() else { return };
    use amdhip64::{
        hipDeviceGraphMemTrim, hipDeviceSetGraphMemAttribute, hipGraphAddMemAllocNode, hipGraphAddMemFreeNode,
        hipGraphAddMemcpyNode1D, hipGraphAddMemsetNode, hipGraphClone, hipGraphCreate, hipGraphExecDestroy,
        hipGraphExecGetFlags, hipGraphHostNodeGetParams, hipGraphInstantiate, hipGraphInstantiateWithFlags,
        hipGraphLaunch, hipGraphMemAllocNodeGetParams, hipGraphMemFreeNodeGetParams,
    };
    const N: usize = (1 << 20) + 1;
    const BLOCK: u64 = 2 << 20;
    ok!(hipDeviceGraphMemTrim(0));
    assert_eq!(graph_mem(hipGraphMemAttrReservedMemCurrent), 0);
    let alloc_params = |bytes| {
        let mut p: hipMemAllocNodeParams = unsafe { std::mem::zeroed() };
        p.poolProps.allocType = hipMemAllocationTypePinned;
        p.poolProps.location = hipMemLocation { type_: hipMemLocationTypeDevice, id: 0 };
        p.bytesize = bytes;
        p
    };
    // A graph: allocate, fill, copy out, free.
    let build = |free: bool| {
        let (mut g, mut alloc, mut set, mut copy, mut out) =
            (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        ok!(hipGraphCreate(&mut g, 0));
        let mut p = alloc_params(N);
        ok!(hipGraphAddMemAllocNode(&mut alloc, g, null(), 0, &mut p));
        assert!(!p.dptr.is_null());
        let fill = hipMemsetParams { dst: p.dptr, elementSize: 1, height: 1, pitch: 0, value: 0x5a, width: N };
        ok!(hipGraphAddMemsetNode(&mut set, g, &alloc, 1, &fill));
        ok!(hipMalloc(&mut out, N));
        ok!(hipGraphAddMemcpyNode1D(&mut copy, g, &set, 1, out, p.dptr, N, hipMemcpyDeviceToDevice));
        let mut freed = null_mut();
        if free {
            ok!(hipGraphAddMemFreeNode(&mut freed, g, &copy, 1, p.dptr));
        }
        (g, alloc, freed, p.dptr, out)
    };
    let filled = |out: *mut c_void| {
        let mut host = vec![0u8; N];
        ok!(hipMemcpy(host.as_mut_ptr().cast(), out, N, hipMemcpyDeviceToHost));
        host.iter().all(|&b| b == 0x5a)
    };
    {
        let (mut g, mut node) = (null_mut(), null_mut());
        ok!(hipGraphCreate(&mut g, 0));
        let mut p = alloc_params(0);
        p.dptr = std::ptr::dangling_mut::<c_void>();
        assert_eq!(unsafe { hipGraphAddMemAllocNode(&mut node, g, null(), 0, &mut p) }, hipErrorInvalidValue);
        assert!(p.dptr.is_null());
        let mut p = alloc_params(N);
        p.poolProps.allocType = 0;
        assert_eq!(unsafe { hipGraphAddMemAllocNode(&mut node, g, null(), 0, &mut p) }, hipErrorInvalidValue);
        ok!(hipGraphDestroy(g));
    }

    let (g, alloc, freed, dptr, out) = build(true);
    let mut kind = hipGraphNodeTypeCount;
    ok!(hipGraphNodeGetType(alloc, &mut kind));
    assert_eq!(kind, hipGraphNodeTypeMemAlloc);
    ok!(hipGraphNodeGetType(freed, &mut kind));
    assert_eq!(kind, hipGraphNodeTypeMemFree);
    let mut back: hipMemAllocNodeParams = unsafe { std::mem::zeroed() };
    ok!(hipGraphMemAllocNodeGetParams(alloc, &mut back));
    assert_eq!((back.bytesize, back.dptr), (N, dptr));
    let mut at: *mut c_void = null_mut();
    ok!(hipGraphMemFreeNodeGetParams(freed, (&raw mut at).cast()));
    assert_eq!(at, dptr);
    let mut host: hipHostNodeParams = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { hipGraphHostNodeGetParams(alloc, &mut host) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipGraphMemFreeNodeGetParams(alloc, (&raw mut at).cast()) }, hipErrorInvalidValue);
    let mut again = null_mut();
    assert_eq!(unsafe { hipGraphAddMemFreeNode(&mut again, g, &freed, 1, dptr) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipGraphAddMemFreeNode(&mut again, g, &freed, 1, out) }, hipErrorInvalidValue);

    let (mut exec, mut second, mut copy, mut copy_exec) = (null_mut(), null_mut(), null_mut(), null_mut());
    ok!(hipGraphInstantiate(&mut exec, g, null_mut(), null_mut(), 0));
    assert_eq!(unsafe { hipGraphInstantiate(&mut second, g, null_mut(), null_mut(), 0) }, hipErrorNotSupported);
    ok!(hipGraphClone(&mut copy, g));
    ok!(hipGraphInstantiate(&mut copy_exec, copy, null_mut(), null_mut(), 0));
    assert_eq!(graph_mem(hipGraphMemAttrUsedMemCurrent), 0);
    for e in [exec, exec, copy_exec] {
        ok!(hipMemset(out, 0, N));
        ok!(hipGraphLaunch(e, null_mut()));
        ok!(hipDeviceSynchronize());
        assert!(filled(out));
        assert_eq!(graph_mem(hipGraphMemAttrUsedMemCurrent), 0);
    }
    assert!(graph_mem(hipGraphMemAttrUsedMemHigh) >= BLOCK);
    assert_eq!(graph_mem(hipGraphMemAttrReservedMemCurrent), BLOCK);
    assert_eq!(graph_mem(hipGraphMemAttrReservedMemHigh), BLOCK);
    let mut zero = 0u64;
    let mut one = 1u64;
    {
        ok!(hipDeviceSetGraphMemAttribute(0, hipGraphMemAttrUsedMemHigh, (&raw mut zero).cast()));
        assert_eq!(graph_mem(hipGraphMemAttrUsedMemHigh), 0);
        let v = (&raw mut one).cast();
        assert_eq!(unsafe { hipDeviceSetGraphMemAttribute(0, hipGraphMemAttrUsedMemHigh, v) }, hipErrorInvalidValue);
        let v = (&raw mut zero).cast();
        assert_eq!(unsafe { hipDeviceSetGraphMemAttribute(0, hipGraphMemAttrUsedMemCurrent, v) }, hipErrorInvalidValue);
        let mut count = 0;
        ok!(hipGetDeviceCount(&mut count));
        let v = (&raw mut one).cast();
        assert_eq!(
            unsafe { amdhip64::hipDeviceGetGraphMemAttribute(count, hipGraphMemAttrUsedMemCurrent, v) },
            hipErrorInvalidDevice
        );
        let none = null_mut();
        assert_eq!(
            unsafe { amdhip64::hipDeviceGetGraphMemAttribute(0, hipGraphMemAttrUsedMemCurrent, none) },
            hipErrorInvalidValue
        );
    }
    ok!(hipDeviceGraphMemTrim(0));
    assert_eq!(graph_mem(hipGraphMemAttrReservedMemCurrent), 0);
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphExecDestroy(copy_exec));
    ok!(hipGraphDestroy(g));
    ok!(hipGraphDestroy(copy));
    ok!(hipFree(out));

    // Allocated and not freed in the graph: used after the launch, a launch again refused, freed outside.
    let (g, _, _, dptr, out) = build(false);
    ok!(hipGraphInstantiate(&mut exec, g, null_mut(), null_mut(), 0));
    ok!(hipGraphLaunch(exec, null_mut()));
    ok!(hipDeviceSynchronize());
    assert!(filled(out));
    assert_eq!(graph_mem(hipGraphMemAttrUsedMemCurrent), BLOCK);
    let mut kept = vec![0u8; 16];
    ok!(hipMemcpy(kept.as_mut_ptr().cast(), dptr, 16, hipMemcpyDeviceToHost));
    assert!(kept.iter().all(|&b| b == 0x5a));
    assert_eq!(unsafe { hipGraphLaunch(exec, null_mut()) }, hipErrorInvalidValue);
    ok!(hipFree(dptr));
    assert_eq!(graph_mem(hipGraphMemAttrUsedMemCurrent), 0);
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphDestroy(g));
    ok!(hipFree(out));
    // With hipGraphInstantiateFlagAutoFreeOnLaunch a launch frees what the last one allocated.
    let (g, _, _, dptr, out) = build(false);
    ok!(hipGraphInstantiateWithFlags(&mut exec, g, hipGraphInstantiateFlagAutoFreeOnLaunch as u64));
    let mut flags = 0;
    ok!(hipGraphExecGetFlags(exec, &mut flags));
    assert_eq!(flags, hipGraphInstantiateFlagAutoFreeOnLaunch as u64);
    for _ in 0..2 {
        ok!(hipMemset(out, 0, N));
        ok!(hipGraphLaunch(exec, null_mut()));
        ok!(hipDeviceSynchronize());
        assert!(filled(out));
        assert_eq!(graph_mem(hipGraphMemAttrUsedMemCurrent), BLOCK);
    }
    ok!(hipFree(dptr));
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphDestroy(g));
    ok!(hipFree(out));
    ok!(hipDeviceGraphMemTrim(0));
}

/// hipMallocAsync and hipFreeAsync captured into a graph make its memory nodes (CLR's `capturehipMallocAsync`,
/// `capturehipFreeAsync`).
#[test]
fn captured_stream_allocations_are_graph_memory_nodes() {
    let Some(_g) = device() else { return };
    use amdhip64::{
        hipFreeAsync, hipGraphExecDestroy, hipGraphInstantiate, hipGraphLaunch, hipMallocAsync, hipMemsetAsync,
    };
    const N: usize = 4096;
    let (mut s, mut g, mut exec, mut p, mut out) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
    ok!(hipStreamCreate(&mut s));
    ok!(hipMalloc(&mut out, N));
    ok!(hipStreamBeginCapture(s, hipStreamCaptureModeGlobal));
    ok!(hipMallocAsync(&mut p, N, s));
    ok!(hipMemsetAsync(p, 7, N, s));
    ok!(hipMemcpyAsync(out, p, N, hipMemcpyDeviceToDevice, s));
    ok!(hipFreeAsync(p, s));
    ok!(hipStreamEndCapture(s, &mut g));
    let mut n = 0;
    ok!(hipGraphGetNodes(g, null_mut(), &mut n));
    let mut nodes = vec![null_mut(); n];
    ok!(hipGraphGetNodes(g, nodes.as_mut_ptr(), &mut n));
    let kinds: Vec<hipGraphNodeType> = nodes
        .iter()
        .map(|&x| {
            let mut k = hipGraphNodeTypeCount;
            ok!(hipGraphNodeGetType(x, &mut k));
            k
        })
        .collect();
    assert!(kinds.contains(&hipGraphNodeTypeMemAlloc) && kinds.contains(&hipGraphNodeTypeMemFree), "{kinds:?}");
    ok!(hipGraphInstantiate(&mut exec, g, null_mut(), null_mut(), 0));
    for _ in 0..2 {
        ok!(hipMemset(out, 0, N));
        ok!(hipGraphLaunch(exec, s));
        ok!(hipStreamSynchronize(s));
        let got: Vec<u8> = {
            let mut h = vec![0u8; N];
            ok!(hipMemcpy(h.as_mut_ptr().cast(), out, N, hipMemcpyDeviceToHost));
            h
        };
        assert!(got.iter().all(|&b| b == 7));
    }
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphDestroy(g));
    ok!(hipFree(out));
    ok!(hipStreamDestroy(s));
    ok!(amdhip64::hipDeviceGraphMemTrim(0));
}
