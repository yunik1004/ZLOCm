//! The HIP runtime beyond plain allocation and launches, on this machine's CUDA driver: strided and array copies,
//! managed and virtual memory, pools, stream operations, capture and graphs, cooperative launches, function
//! queries. Each test returns early, passing, when no CUDA device is present.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipArrayGetInfo, hipCreateChannelDesc, hipDeviceGetByPCIBusId, hipDeviceGetCacheConfig, hipDeviceGetDefaultMemPool,
    hipDeviceGetLimit, hipDeviceGetPCIBusId, hipDeviceSetLimit, hipDeviceSynchronize, hipDrvGetErrorName,
    hipDrvLaunchKernelEx, hipFree, hipFreeArray, hipFreeAsync, hipFuncGetAttribute, hipGetLastError, hipGetProcAddress,
    hipGetStreamDeviceId, hipGraphAddHostNode, hipGraphAddKernelNode, hipGraphAddMemcpyNode1D, hipGraphAddMemsetNode,
    hipGraphClone, hipGraphCreate, hipGraphDestroy, hipGraphExecDestroy, hipGraphGetNodes, hipGraphGetRootNodes,
    hipGraphInstantiate, hipGraphInstantiateWithFlags, hipGraphKernelNodeGetParams, hipGraphLaunch,
    hipGraphNodeFindInClone, hipGraphNodeGetDependencies, hipGraphNodeGetType, hipKernelNameRef, hipLaunchHostFunc,
    hipMalloc3D, hipMallocArray, hipMallocFromPoolAsync, hipMallocManaged, hipMallocPitch, hipMemAddressFree,
    hipMemAddressReserve, hipMemAdvise, hipMemCreate, hipMemGetAccess, hipMemGetAddressRange,
    hipMemGetAllocationGranularity, hipMemGetAllocationPropertiesFromHandle, hipMemMap, hipMemPoolCreate,
    hipMemPoolDestroy, hipMemPoolGetAttribute, hipMemPoolSetAttribute, hipMemPoolTrimTo, hipMemPrefetchAsync,
    hipMemRangeGetAttribute, hipMemRelease, hipMemSetAccess, hipMemUnmap, hipMemcpy, hipMemcpy2D, hipMemcpy2DAsync,
    hipMemcpy2DFromArray, hipMemcpy2DToArray, hipMemcpy3D, hipMemcpyAsync, hipMemcpyFromArray, hipMemset2D,
    hipMemset3D, hipMemsetAsync, hipMemsetD32, hipMemsetD32Async, hipModuleLaunchCooperativeKernel,
    hipModuleLaunchKernel, hipPointerGetAttribute, hipStreamBeginCapture, hipStreamCreate, hipStreamCreateWithFlags,
    hipStreamDestroy, hipStreamEndCapture, hipStreamGetId, hipStreamIsCapturing, hipStreamSynchronize,
    hipStreamWaitValue32, hipStreamWriteValue32, hipStreamWriteValue64,
};
use common::*;
use std::ffi::{CStr, c_int, c_uint, c_void};
use std::ptr::{null, null_mut};
use std::sync::RwLock;

/// Held shared by every test, and exclusively by the one that captures a stream: work the capture cannot take in
/// (another thread's device synchronization, as CUDA and HIP rule) must not run while it captures.
static CAPTURE: RwLock<()> = RwLock::new(());
use std::sync::atomic::{AtomicU32, Ordering};
use zlocm_hip_sys::*;

#[test]
fn pitched_2d_copies_keep_rows_apart() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let (w, h) = (100usize, 7usize);
    let host: Vec<u8> = (0..w * h).map(|i| (i * 7 % 251) as u8).collect();
    let (mut dev, mut pitch) = (null_mut(), 0usize);
    ok!(hipMallocPitch(&mut dev, &mut pitch, w, h));
    assert!(pitch >= w);
    ok!(hipMemset2D(dev, pitch, 0xee, pitch, h));
    ok!(hipMemcpy2D(dev, pitch, host.as_ptr().cast(), w, w, h, hipMemcpyHostToDevice));
    // The whole pitched block: each row's padding is still the fill.
    let mut back = vec![0u8; pitch * h];
    ok!(hipMemcpy(back.as_mut_ptr().cast(), dev, pitch * h, hipMemcpyDeviceToHost));
    for y in 0..h {
        assert_eq!(&back[y * pitch..y * pitch + w], &host[y * w..(y + 1) * w], "row {y}");
        assert!(back[y * pitch + w..(y + 1) * pitch].iter().all(|&b| b == 0xee), "padding of row {y}");
    }
    // Asynchronously, a 2D copy back into packed rows.
    let mut packed = vec![0u8; w * h];
    ok!(hipMemcpy2DAsync(packed.as_mut_ptr().cast(), w, dev, pitch, w, h, hipMemcpyDeviceToHost, null_mut()));
    ok!(hipStreamSynchronize(null_mut()));
    assert_eq!(packed, host);
    ok!(hipFree(dev));
}

#[test]
fn three_dimensional_copy_and_fill() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let e = hipExtent { width: 16, height: 4, depth: 3 };
    let mut p = hipPitchedPtr::default();
    ok!(hipMalloc3D(&mut p, e));
    ok!(hipMemset3D(p, 0x11, e));
    let host: Vec<u8> = (0..16 * 4 * 3).map(|i| i as u8).collect();
    let mut copy = hipMemcpy3DParms {
        srcPtr: hipPitchedPtr { ptr: host.as_ptr() as *mut c_void, pitch: 16, xsize: 16, ysize: 4 },
        dstPtr: p,
        extent: e,
        kind: hipMemcpyHostToDevice,
        ..Default::default()
    };
    // Only the first two slices.
    copy.extent.depth = 2;
    ok!(hipMemcpy3D(&copy));
    let mut back = vec![0u8; 16 * 4 * 3];
    let down = hipMemcpy3DParms {
        srcPtr: p,
        dstPtr: hipPitchedPtr { ptr: back.as_mut_ptr().cast(), pitch: 16, xsize: 16, ysize: 4 },
        extent: e,
        kind: hipMemcpyDeviceToHost,
        ..Default::default()
    };
    ok!(hipMemcpy3D(&down));
    assert_eq!(&back[..128], &host[..128]);
    assert!(back[128..].iter().all(|&b| b == 0x11), "third slice keeps the fill");
    ok!(hipFree(p.ptr));
}

#[test]
fn arrays_round_trip() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let desc = unsafe { hipCreateChannelDesc(32, 0, 0, 0, hipChannelFormatKindFloat) };
    let mut a: hipArray_t = null_mut();
    ok!(hipMallocArray(&mut a, &desc, 8, 4, 0));
    let (mut d2, mut e, mut flags) = (hipChannelFormatDesc::default(), hipExtent::default(), 0);
    ok!(hipArrayGetInfo(&mut d2, &mut e, &mut flags, a));
    assert_eq!((d2.x, d2.y, d2.f, e.width, e.height), (32, 0, hipChannelFormatKindFloat, 8, 4));
    let host: Vec<f32> = (0..32).map(|i| i as f32).collect();
    ok!(hipMemcpy2DToArray(a, 0, 0, host.as_ptr().cast(), 32, 32, 4, hipMemcpyHostToDevice));
    let mut back = vec![0f32; 32];
    ok!(hipMemcpy2DFromArray(back.as_mut_ptr().cast(), 32, a, 0, 0, 32, 4, hipMemcpyDeviceToHost));
    assert_eq!(back, host);
    // The deprecated linear copy continues on the next row: 12 floats from row 0, column 4.
    let mut part = vec![0f32; 12];
    ok!(hipMemcpyFromArray(part.as_mut_ptr().cast(), a, 16, 0, 48, hipMemcpyDeviceToHost));
    assert_eq!(part, host[4..16]);
    ok!(hipFreeArray(a));
}

#[test]
fn managed_memory_is_reachable_from_both_sides() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let mut m: *mut c_void = null_mut();
    ok!(hipMallocManaged(&mut m, 4096, hipMemAttachGlobal));
    let s = unsafe { std::slice::from_raw_parts_mut(m.cast::<u32>(), 1024) };
    s.iter_mut().enumerate().for_each(|(i, v)| *v = i as u32);
    ok!(hipMemAdvise(m, 4096, hipMemAdviseSetReadMostly, 0));
    ok!(hipMemPrefetchAsync(m, 4096, 0, null_mut()));
    ok!(hipMemsetD32Async(m, 7, 512, null_mut()));
    ok!(hipDeviceSynchronize());
    assert!(s[..512].iter().all(|&v| v == 7));
    assert_eq!(s[1000], 1000);
    let mut managed: c_uint = 0;
    ok!(hipPointerGetAttribute((&raw mut managed).cast(), HIP_POINTER_ATTRIBUTE_IS_MANAGED, m));
    assert_eq!(managed, 1);
    let mut ty: c_uint = 0;
    ok!(hipPointerGetAttribute((&raw mut ty).cast(), HIP_POINTER_ATTRIBUTE_MEMORY_TYPE, m));
    let mut read_mostly: c_int = 0;
    ok!(hipMemRangeGetAttribute((&raw mut read_mostly).cast(), 4, hipMemRangeAttributeReadMostly, m, 4096));
    assert_eq!(read_mostly, 1);
    let (mut base, mut size) = (null_mut(), 0);
    ok!(hipMemGetAddressRange(&mut base, &mut size, m.add(100)));
    assert_eq!((base, size), (m, 4096));
    ok!(hipFree(m));
}

#[test]
fn virtual_memory_maps_a_physical_allocation() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let prop = hipMemAllocationProp {
        type_: hipMemAllocationTypePinned,
        location: hipMemLocation { type_: hipMemLocationTypeDevice, id: 0 },
        ..Default::default()
    };
    let mut granularity = 0;
    ok!(hipMemGetAllocationGranularity(&mut granularity, &prop, hipMemAllocationGranularityMinimum));
    assert!(granularity.is_power_of_two());
    let mut handle: hipMemGenericAllocationHandle_t = null_mut();
    ok!(hipMemCreate(&mut handle, granularity, &prop, 0));
    let mut va = null_mut();
    ok!(hipMemAddressReserve(&mut va, granularity, 0, null_mut(), 0));
    ok!(hipMemMap(va, granularity, 0, handle, 0));
    let access = hipMemAccessDesc { location: prop.location, flags: hipMemAccessFlagsProtReadWrite };
    ok!(hipMemSetAccess(va, granularity, &access, 1));
    let mut flags = 0;
    ok!(hipMemGetAccess(&mut flags, &prop.location, va));
    assert_eq!(flags, hipMemAccessFlagsProtReadWrite as u64);
    ok!(hipMemsetD32(va, 0x1234_5678, granularity / 4));
    let mut back = [0u32; 4];
    ok!(hipMemcpy(back.as_mut_ptr().cast(), va, 16, hipMemcpyDeviceToHost));
    assert_eq!(back, [0x1234_5678; 4]);
    let mut got = hipMemAllocationProp::default();
    ok!(hipMemGetAllocationPropertiesFromHandle(&mut got, handle));
    assert_eq!((got.type_, got.location.id), (hipMemAllocationTypePinned, 0));
    ok!(hipMemUnmap(va, granularity));
    ok!(hipMemRelease(handle));
    ok!(hipMemAddressFree(va, granularity));
}

#[test]
fn pool_allocations_follow_the_stream() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let props = hipMemPoolProps {
        allocType: hipMemAllocationTypePinned,
        location: hipMemLocation { type_: hipMemLocationTypeDevice, id: 0 },
        ..Default::default()
    };
    let mut pool: hipMemPool_t = null_mut();
    ok!(hipMemPoolCreate(&mut pool, &props));
    let mut threshold = u64::MAX;
    ok!(hipMemPoolSetAttribute(pool, hipMemPoolAttrReleaseThreshold, (&raw mut threshold).cast()));
    let mut back = 0u64;
    ok!(hipMemPoolGetAttribute(pool, hipMemPoolAttrReleaseThreshold, (&raw mut back).cast()));
    assert_eq!(back, u64::MAX);
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreate(&mut stream));
    let mut p = null_mut();
    ok!(hipMallocFromPoolAsync(&mut p, 1 << 20, pool, stream));
    ok!(hipMemsetAsync(p, 3, 1 << 20, stream));
    let mut host = [0u8; 8];
    ok!(hipMemcpyAsync(host.as_mut_ptr().cast(), p, 8, hipMemcpyDeviceToHost, stream));
    ok!(hipFreeAsync(p, stream));
    ok!(hipStreamSynchronize(stream));
    assert_eq!(host, [3; 8]);
    let mut default_pool: hipMemPool_t = null_mut();
    ok!(hipDeviceGetDefaultMemPool(&mut default_pool, 0));
    assert!(!default_pool.is_null());
    ok!(hipMemPoolTrimTo(pool, 0));
    ok!(hipMemPoolDestroy(pool));
    ok!(hipStreamDestroy(stream));
}

static HOST_CALLS: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" fn count_call(data: *mut c_void) {
    HOST_CALLS.fetch_add(data as usize as u32, Ordering::SeqCst);
}

#[test]
fn stream_host_functions_and_memory_operations() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreate(&mut stream));
    let flag = upload(&[0u32; 2]);
    ok!(hipStreamWriteValue32(stream, flag, 5, 0));
    ok!(hipStreamWaitValue32(stream, flag, 5, hipStreamWaitValueEq, u32::MAX));
    ok!(hipStreamWriteValue64(stream, flag, 0x0000_0009_0000_0008, 0));
    let before = HOST_CALLS.load(Ordering::SeqCst);
    ok!(hipLaunchHostFunc(stream, Some(count_call), 3 as *mut c_void));
    ok!(hipStreamSynchronize(stream));
    assert_eq!(HOST_CALLS.load(Ordering::SeqCst), before + 3);
    let got: Vec<u32> = download(flag, 2);
    assert_eq!(got, [8, 9]);
    let mut id = 0;
    ok!(hipStreamGetId(stream, &mut id));
    assert_eq!(unsafe { hipGetStreamDeviceId(stream) }, 0);
    // A mask CUDA cannot express is refused.
    assert_eq!(
        unsafe { hipStreamWaitValue32(stream, null_mut(), 1, hipStreamWaitValueEq, 0xff) },
        hipErrorNotSupported
    );
    unsafe { hipGetLastError() };
    ok!(hipStreamDestroy(stream));
}

#[test]
fn captured_work_replays_as_a_graph() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.write().unwrap_or_else(|e| e.into_inner());
    let n = 256i32;
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, 1));
    let (mut out, mut inp, mut n_) = (upload(&vec![0f32; 256]), upload(&vec![1f32; 256]), n);
    // A module of its own: the kernel is translated and loaded during the capture.
    let f = function("add_one");
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n_)];
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeThreadLocal));
    let mut status = 0;
    ok!(hipStreamIsCapturing(stream, &mut status));
    assert_eq!(status, hipStreamCaptureStatusActive);
    ok!(hipModuleLaunchKernel(f, 1, 1, 1, 256, 1, 1, 0, stream, args.as_mut_ptr(), null_mut()));
    // The output becomes the next input: each replay adds one more.
    ok!(hipMemcpyAsync(inp, out, 1024, hipMemcpyDeviceToDevice, stream));
    let mut graph: hipGraph_t = null_mut();
    ok!(hipStreamEndCapture(stream, &mut graph));
    let mut count = 0;
    ok!(hipGraphGetNodes(graph, null_mut(), &mut count));
    assert_eq!(count, 2);
    let mut exec: hipGraphExec_t = null_mut();
    ok!(hipGraphInstantiateWithFlags(&mut exec, graph, 0));
    for _ in 0..3 {
        ok!(hipGraphLaunch(exec, stream));
    }
    ok!(hipStreamSynchronize(stream));
    let got: Vec<f32> = download(out, 256);
    assert!(got.iter().all(|&v| v == 4.0), "{:?}", &got[..4]);
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphDestroy(graph));
    ok!(hipFree(inp));
    ok!(hipStreamDestroy(stream));
}

#[test]
fn explicit_graph_of_kernel_copy_fill_and_host_nodes() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let n = 1000i32;
    let host: Vec<f32> = (0..n).map(|i| i as f32).collect();
    let (mut out, mut inp, mut n_) = (upload(&vec![0f32; 1000]), upload(&vec![0f32; 1000]), n);
    let mut graph: hipGraph_t = null_mut();
    ok!(hipGraphCreate(&mut graph, 0));
    // Fill the output, copy the input up, run add_one, then a host node counting.
    let fill = hipMemsetParams { dst: out, elementSize: 4, height: 1, pitch: 0, value: 0, width: 1000 };
    let (mut fill_node, mut copy_node, mut kernel_node, mut host_node): (
        hipGraphNode_t,
        hipGraphNode_t,
        hipGraphNode_t,
        hipGraphNode_t,
    ) = (null_mut(), null_mut(), null_mut(), null_mut());
    ok!(hipGraphAddMemsetNode(&mut fill_node, graph, null(), 0, &fill));
    ok!(hipGraphAddMemcpyNode1D(
        &mut copy_node,
        graph,
        null(),
        0,
        inp,
        host.as_ptr().cast(),
        4000,
        hipMemcpyHostToDevice
    ));
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n_)];
    let params = hipKernelNodeParams {
        blockDim: dim3 { x: 256, y: 1, z: 1 },
        extra: null_mut(),
        func: function("add_one").cast(),
        gridDim: dim3 { x: 4, y: 1, z: 1 },
        kernelParams: args.as_mut_ptr(),
        sharedMemBytes: 0,
    };
    let deps = [fill_node, copy_node];
    ok!(hipGraphAddKernelNode(&mut kernel_node, graph, deps.as_ptr(), 2, &params));
    let hp = hipHostNodeParams { fn_: Some(count_call), userData: 10 as *mut c_void };
    ok!(hipGraphAddHostNode(&mut host_node, graph, &kernel_node, 1, &hp));
    let mut ty = 0;
    ok!(hipGraphNodeGetType(kernel_node, &mut ty));
    assert_eq!(ty, hipGraphNodeTypeKernel);
    let mut back = hipKernelNodeParams::default();
    ok!(hipGraphKernelNodeGetParams(kernel_node, &mut back));
    assert_eq!((back.gridDim.x, back.blockDim.x), (4, 256));
    let mut ndeps = 0;
    ok!(hipGraphNodeGetDependencies(kernel_node, null_mut(), &mut ndeps));
    assert_eq!(ndeps, 2);
    let mut roots = 0;
    ok!(hipGraphGetRootNodes(graph, null_mut(), &mut roots));
    assert_eq!(roots, 2);
    let mut exec: hipGraphExec_t = null_mut();
    ok!(hipGraphInstantiate(&mut exec, graph, null_mut(), null_mut(), 0));
    let before = HOST_CALLS.load(Ordering::SeqCst);
    ok!(hipGraphLaunch(exec, null_mut()));
    ok!(hipStreamSynchronize(null_mut()));
    assert_eq!(HOST_CALLS.load(Ordering::SeqCst), before + 10);
    let got: Vec<f32> = download(out, 1000);
    for i in 0..1000 {
        assert_eq!(got[i], host[i] + 1.0, "element {i}");
    }
    // A clone keeps the kernel node's parameters.
    let mut clone: hipGraph_t = null_mut();
    ok!(hipGraphClone(&mut clone, graph));
    let mut cloned: hipGraphNode_t = null_mut();
    ok!(hipGraphNodeFindInClone(&mut cloned, kernel_node, clone));
    ok!(hipGraphKernelNodeGetParams(cloned, &mut back));
    assert_eq!(back.gridDim.x, 4);
    ok!(hipGraphDestroy(clone));
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphDestroy(graph));
    ok!(hipFree(inp));
}

#[test]
fn cooperative_launch_synchronizes_the_grid() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let f = function_in(cooperative(), "grid_total");
    let blocks = 32u32;
    let (mut counter, mut out) = (upload(&[0i32]), upload(&vec![0i32; 32 * 64]));
    let mut args = [arg(&mut counter), arg(&mut out)];
    ok!(hipModuleLaunchCooperativeKernel(f, blocks, 1, 1, 64, 1, 1, 0, null_mut(), args.as_mut_ptr()));
    ok!(hipDeviceSynchronize());
    let got: Vec<i32> = download(out, 32 * 64);
    let total = (blocks * (blocks + 1) / 2) as i32;
    assert!(got.iter().all(|&v| v == total), "every work-item sees {total}: {:?}", &got[..8]);
    ok!(hipFree(counter));
}

#[test]
fn function_queries() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let f = function("saxpy");
    let name = unsafe { CStr::from_ptr(hipKernelNameRef(f)) };
    assert_eq!(name.to_str().unwrap(), "saxpy");
    let mut threads = 0;
    ok!(hipFuncGetAttribute(&mut threads, HIP_FUNC_ATTRIBUTE_MAX_THREADS_PER_BLOCK, f));
    assert!(threads >= 256);
    // The driver's extended launch with a configuration.
    let n = 64i32;
    let (mut a, mut x, mut y, mut n_) = (2f32, upload(&vec![1f32; 64]), upload(&vec![1f32; 64]), n);
    let mut args = [arg(&mut a), arg(&mut x), arg(&mut y), arg(&mut n_)];
    let config = HIP_LAUNCH_CONFIG {
        gridDimX: 1,
        gridDimY: 1,
        gridDimZ: 1,
        blockDimX: 64,
        blockDimY: 1,
        blockDimZ: 1,
        sharedMemBytes: 0,
        hStream: null_mut(),
        attrs: null_mut(),
        numAttrs: 0,
    };
    ok!(hipDrvLaunchKernelEx(&config, f, args.as_mut_ptr(), null_mut()));
    let got: Vec<f32> = download(y, 64);
    assert!(got.iter().all(|&v| v == 3.0));
    ok!(hipFree(x));
    // Exported functions by name.
    let mut p = null_mut();
    let mut status = 0;
    ok!(hipGetProcAddress(c"hipMalloc".as_ptr(), &mut p, 0, 0, &mut status));
    assert!(!p.is_null());
    assert_eq!(status, HIP_GET_PROC_ADDRESS_SUCCESS);
}

#[test]
fn peer_and_limit_queries() {
    if !have_device() {
        return;
    }
    let _guard = CAPTURE.read().unwrap_or_else(|e| e.into_inner());
    let mut stack = 0;
    ok!(hipDeviceGetLimit(&mut stack, hipLimitStackSize));
    assert!(stack > 0);
    ok!(hipDeviceSetLimit(hipLimitStackSize, stack));
    let mut cfg = 0;
    ok!(hipDeviceGetCacheConfig(&mut cfg));
    let mut bus = [0 as std::ffi::c_char; 32];
    ok!(hipDeviceGetPCIBusId(bus.as_mut_ptr(), 32, 0));
    let mut dev = -1;
    ok!(hipDeviceGetByPCIBusId(&mut dev, bus.as_ptr()));
    assert_eq!(dev, 0);
    let mut name = null();
    ok!(hipDrvGetErrorName(hipErrorInvalidValue, &mut name));
    assert_eq!(unsafe { CStr::from_ptr(name) }.to_str().unwrap(), "hipErrorInvalidValue");
}

#[test]
fn api_names_of_tracing_ids() {
    let name = |id| unsafe { std::ffi::CStr::from_ptr(hipApiName(id)) }.to_str().unwrap();
    assert_eq!(name(3), "hipArray3DCreate");
    assert_eq!(name(449), "hipOccupancyAvailableDynamicSMemPerBlock");
    assert_eq!(name(0), "unknown");
    assert_eq!(name(100_000), "unknown");
}

#[test]
fn textures_are_not_supported_as_on_amd() {
    if !have_device() {
        return;
    }
    let mut v = -1;
    assert_eq!(unsafe { hipDeviceGetAttribute(&mut v, hipDeviceAttributeImageSupport, 0) }, hipSuccess);
    assert_eq!(v, 0);
    let res = hipResourceDesc::default();
    let tex = hipTextureDesc::default();
    let mut t = std::ptr::null_mut();
    assert_eq!(unsafe { hipCreateTextureObject(&mut t, &res, &tex, std::ptr::null()) }, hipErrorNotSupported);
    assert_eq!(unsafe { hipGetLastError() }, hipErrorNotSupported);
    assert_eq!(unsafe { hipDestroyTextureObject(std::ptr::null_mut()) }, hipSuccess);
    assert_eq!(unsafe { hipDestroySurfaceObject(std::ptr::null_mut()) }, hipSuccess);
}

/// Every attribute of ROCm 7.2.4's `hipDeviceAttribute_t` is answered as AMD's runtime answers it: a value, or
/// `hipErrorInvalidValue` for the ones AMD's runtime does not answer either.
#[test]
fn device_attributes_answer_as_amd() {
    if !have_device() {
        return;
    }
    let get = |a: hipDeviceAttribute_t| {
        let mut v = -7;
        let r = unsafe { amdhip64::hipDeviceGetAttribute(&mut v, a, 0) };
        (r, v)
    };
    // (CudaCompatibleBegin is EccEnabled's number, AmdSpecificBegin ClockInstructionRate's.)
    let refused = [
        hipDeviceAttributeLuid,
        hipDeviceAttributeMaxSurface1DLayered,
        hipDeviceAttributeMaxSurface2D,
        hipDeviceAttributeMaxSurface2DLayered,
        hipDeviceAttributeMaxSurface3D,
        hipDeviceAttributeMaxSurfaceCubemap,
        hipDeviceAttributeMaxSurfaceCubemapLayered,
        hipDeviceAttributeMaxTexture1DLayered,
        hipDeviceAttributeMaxTexture2DGather,
        hipDeviceAttributeMaxTexture2DLayered,
        hipDeviceAttributeMaxTexture2DLinear,
        hipDeviceAttributeMaxTexture2DMipmap,
        hipDeviceAttributeMaxTexture3DAlt,
        hipDeviceAttributeMaxTextureCubemapLayered,
        hipDeviceAttributeMaxThreadsDim,
        hipDeviceAttributeUnused1,
        hipDeviceAttributeSingleToDoublePrecisionPerfRatio,
        hipDeviceAttributeTccDriver,
        hipDeviceAttributeUnused2,
        hipDeviceAttributeClockInstructionRate,
        hipDeviceAttributeUnused3,
        hipDeviceAttributeUnused4,
        hipDeviceAttributeUnused5,
        hipDeviceAttributeHdpMemFlushCntl,
        hipDeviceAttributeHdpRegFlushCntl,
    ];
    for a in (0..=92).chain(10000..=10020) {
        let (r, _) = get(a);
        let want = if refused.contains(&a) { hipErrorInvalidValue } else { hipSuccess };
        assert_eq!(r, want, "attribute {a}");
    }
    assert_eq!(get(hipDeviceAttributeCudaCompatibleEnd).0, hipErrorInvalidValue);

    let mut p = hipDeviceProp_tR0600::default();
    assert_eq!(unsafe { amdhip64::hipGetDevicePropertiesR0600(&mut p, 0) }, hipSuccess);
    let arch = unsafe { CStr::from_ptr(p.gcnArchName.as_ptr()) }.to_str().unwrap();
    let profile = zlocm_isa::profile(arch).unwrap();
    assert_eq!(get(hipDeviceAttributeMaxAvailableVgprsPerThread), (hipSuccess, profile.vgprs as c_int));
    assert_eq!(p.regsPerBlock, (profile.vgprs * 4 * profile.wave_size) as c_int);
    assert_eq!(p.maxBlocksPerMultiProcessor, p.maxThreadsPerMultiProcessor / p.warpSize);
    assert_eq!(get(hipDeviceAttributeWallClockRate), (hipSuccess, 100_000));
    assert_eq!(get(hipDeviceAttributeTotalGlobalMem).1 as usize, p.totalGlobalMem.min(i32::MAX as usize));
    let xccs = profile.device.xccs.unwrap_or(1) as c_int;
    assert_eq!(get(hipDeviceAttributeNumberOfXccs), (hipSuccess, xccs));
    let chip = profile.device.pci_chip_id.unwrap_or(0) as c_int;
    assert_eq!(get(hipDeviceAttributePciChipId), (hipSuccess, chip));
    assert_eq!(get(hipDeviceAttributeMaxTexture1DWidth), (hipSuccess, 0));
}

/// Fine-grained memory is reachable from the host as soon as the device's writes are done.
#[test]
fn fine_grained_memory_is_host_coherent() {
    if !have_device() {
        return;
    }
    for flags in [hipDeviceMallocFinegrained, hipMallocSignalMemory, hipDeviceMallocUncached] {
        let mut p = null_mut();
        assert_eq!(unsafe { amdhip64::hipExtMallocWithFlags(&mut p, 64 * 4, flags) }, hipSuccess);
        ok!(hipMemsetD32(p.cast(), 0x1234_5678, 64));
        ok!(hipDeviceSynchronize());
        let host = unsafe { std::slice::from_raw_parts(p as *const u32, 64) };
        assert!(host.iter().all(|&x| x == 0x1234_5678), "flags {flags}");
        ok!(hipFree(p));
    }
    let mut p = null_mut();
    assert_eq!(unsafe { amdhip64::hipExtMallocWithFlags(&mut p, 64, 0x100) }, hipErrorInvalidValue);
}
