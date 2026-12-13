//! The HIP runtime beyond plain allocation and launches, on this machine's CUDA driver: strided and array copies,
//! managed and virtual memory, pools, stream operations, capture and graphs, cooperative launches, function
//! queries. Tests that exercise the GPU require a CUDA device.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipArrayGetInfo, hipCreateChannelDesc, hipDeviceGetByPCIBusId, hipDeviceGetCacheConfig, hipDeviceGetDefaultMemPool,
    hipDeviceGetLimit, hipDeviceGetPCIBusId, hipDeviceSetLimit, hipDeviceSynchronize, hipDrvGetErrorName,
    hipDrvGraphMemcpyNodeGetParams, hipDrvGraphMemcpyNodeSetParams, hipDrvLaunchKernelEx, hipFree, hipFreeArray,
    hipFreeAsync, hipFuncGetAttribute, hipGetDriverEntryPoint, hipGetLastError, hipGetProcAddress,
    hipGetStreamDeviceId, hipGraphAddChildGraphNode, hipGraphAddHostNode, hipGraphAddKernelNode,
    hipGraphAddMemcpyNode1D, hipGraphAddMemsetNode, hipGraphClone, hipGraphCreate, hipGraphDestroy,
    hipGraphExecDestroy, hipGraphExecKernelNodeSetParams, hipGraphGetNodes, hipGraphGetRootNodes, hipGraphInstantiate,
    hipGraphInstantiateWithFlags, hipGraphKernelNodeGetParams, hipGraphLaunch, hipGraphMemcpyNodeGetParams,
    hipGraphNodeFindInClone, hipGraphNodeGetDependencies, hipGraphNodeGetType, hipHostFree, hipHostMalloc,
    hipKernelNameRef, hipLaunchHostFunc, hipMalloc3D, hipMallocArray, hipMallocFromPoolAsync, hipMallocManaged,
    hipMallocPitch, hipMemAddressFree, hipMemAddressReserve, hipMemAdvise, hipMemCreate, hipMemGetAccess,
    hipMemGetAddressRange, hipMemGetAllocationGranularity, hipMemGetAllocationPropertiesFromHandle, hipMemMap,
    hipMemPoolCreate, hipMemPoolDestroy, hipMemPoolGetAttribute, hipMemPoolSetAttribute, hipMemPoolTrimTo,
    hipMemPrefetchAsync, hipMemRangeGetAttribute, hipMemRelease, hipMemSetAccess, hipMemUnmap, hipMemcpy, hipMemcpy2D,
    hipMemcpy2DAsync, hipMemcpy2DFromArray, hipMemcpy2DToArray, hipMemcpy3D, hipMemcpyAsync, hipMemcpyFromArray,
    hipMemset2D, hipMemset3D, hipMemsetAsync, hipMemsetD32, hipMemsetD32Async, hipModuleGetFunction,
    hipModuleGetFunctionCount, hipModuleGetGlobal, hipModuleLaunchCooperativeKernel,
    hipModuleLaunchCooperativeKernelMultiDevice, hipModuleLaunchKernel, hipModuleLoadData, hipModuleUnload,
    hipPointerGetAttribute, hipPointerGetAttributes, hipStreamBeginCapture, hipStreamCreate, hipStreamCreateWithFlags,
    hipStreamDestroy, hipStreamEndCapture, hipStreamGetId, hipStreamIsCapturing, hipStreamSynchronize,
    hipStreamWaitValue32, hipStreamWaitValue64, hipStreamWriteValue32, hipStreamWriteValue64,
};
use common::*;
use std::ffi::{CStr, c_int, c_uint, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use zlocm_hip_sys::*;

/// Held shared by every test, and exclusively by the ones other work must not overlap: the one that captures a
/// stream (another thread's device synchronization, which the capture cannot take in, as CUDA and HIP rule), the
/// ones that look at freed addresses or hold streams back, and the one that reads managed memory's read-mostly
/// advice back (CUDA reports it unset while another thread allocates and frees managed memory).
static LOCK: RwLock<()> = RwLock::new(());

/// `LOCK` held shared.
fn lock() -> RwLockReadGuard<'static, ()> {
    LOCK.read().unwrap_or_else(|e| e.into_inner())
}

/// `LOCK` held shared; the test fails without a device.
fn shared() -> Option<RwLockReadGuard<'static, ()>> {
    have_device().then(lock)
}

/// `LOCK` held exclusively; the test fails without a device.
fn exclusive() -> Option<RwLockWriteGuard<'static, ()>> {
    have_device().then(|| LOCK.write().unwrap_or_else(|e| e.into_inner()))
}

#[test]
fn pitched_2d_copies_keep_rows_apart() {
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = exclusive() else { return };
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
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = shared() else { return };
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
    // A wait needs memory and one of HIP's conditions, as AMD's runtime checks.
    assert_eq!(
        unsafe { hipStreamWaitValue32(stream, null_mut(), 1, hipStreamWaitValueEq, 0xff) },
        hipErrorInvalidValue
    );
    assert_eq!(unsafe { hipStreamWaitValue32(stream, flag, 1, 4, u32::MAX) }, hipErrorInvalidValue);
    unsafe { hipGetLastError() };
    ok!(hipStreamDestroy(stream));
}

#[test]
fn waits_with_a_mask_or_an_unsigned_order_hold_the_stream_until_the_value_matches() {
    let Some(_guard) = exclusive() else { return };
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreate(&mut stream));
    let (mut gate, mut mark) = (null_mut(), null_mut());
    ok!(hipHostMalloc(&mut gate, 16, 0));
    ok!(hipHostMalloc(&mut mark, 4, 0));
    // The gate, a second gate another stream waits on, the stream's mark past the wait; as addresses for a thread.
    let (gate64, other_gate, mark) = (gate as usize, gate as usize + 8, mark as usize);
    let at = |p: usize| p as *mut u64;
    // Whether the stream is held at a wait with the gate at `closed`: another thread looks at the mark, then opens
    // the gate at `open` (and the second gate), while this one may be inside the launch of the polling kernel
    // (compute-sanitizer returns from a launch when the kernel ends).
    let held = |closed: u64, open: u64, wait: &dyn Fn()| {
        unsafe { (at(gate64).write_volatile(closed), at(mark).cast::<u32>().write_volatile(0)) };
        let opener = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let was_held = unsafe { at(mark).cast::<u32>().read_volatile() } == 0;
            unsafe { (at(gate64).write_volatile(open), at(other_gate).write_volatile(7)) };
            was_held
        });
        wait();
        ok!(hipStreamWriteValue32(stream, mark as *mut c_void, 1, 0));
        let was_held = opener.join().unwrap();
        ok!(hipStreamSynchronize(stream));
        assert_eq!(unsafe { at(mark).cast::<u32>().read_volatile() }, 1);
        was_held
    };
    let wait32 = |value, flags, mask| move || ok!(hipStreamWaitValue32(stream, gate, value, flags, mask));
    // The first polling wait, while another stream is held by CUDA's own wait: its kernel was loaded before.
    let mut other: hipStream_t = null_mut();
    ok!(hipStreamCreate(&mut other));
    unsafe { at(other_gate).write_volatile(0) };
    ok!(hipStreamWaitValue64(other, other_gate as *mut c_void, 7, hipStreamWaitValueEq, u64::MAX));
    assert!(held(0x2F, 0x1F, &wait32(0x10, hipStreamWaitValueEq, 0xF0)));
    ok!(hipStreamSynchronize(other));
    ok!(hipStreamDestroy(other));
    // Equal under a mask: 0x2F & 0xF0 is not 0x10, 0x1F & 0xF0 is.
    assert!(held(0x2F, 0x1F, &wait32(0x10, hipStreamWaitValueEq, 0xF0)));
    // Unsigned: 0x8000_0000 >= 0, which CUDA's cyclic order denies; 5 < 0x8000_0000 <= 0x9000_0000.
    assert!(!held(0x8000_0000, 0x8000_0000, &wait32(0, hipStreamWaitValueGte, u32::MAX)));
    assert!(held(5, 0x9000_0000, &wait32(0x8000_0000, hipStreamWaitValueGte, u32::MAX)));
    // Nor under a mask: a bit of 0xF clear in both the value (0x3) and the gate.
    assert!(held(0xFC, 0xF8, &wait32(0x3, hipStreamWaitValueNor, 0xF)));
    // And under a mask, which CUDA's own wait takes folded.
    assert!(held(0x10, 0x01, &wait32(0x3, hipStreamWaitValueAnd, 0xF)));
    // 64 bits: the high word under a mask.
    let wait64 = |value, flags, mask| move || ok!(hipStreamWaitValue64(stream, gate, value, flags, mask));
    assert!(held(0x2_0000_0005, 0x1_FFFF_FFFF, &wait64(0x1_0000_0000, hipStreamWaitValueEq, 0xF_0000_0000)));
    assert!(held(1, 1 << 63, &wait64(1 << 62, hipStreamWaitValueGte, u64::MAX)));
    ok!(hipStreamDestroy(stream));
    ok!(hipHostFree(gate));
    ok!(hipHostFree(mark as *mut c_void));
}

#[test]
fn captured_work_replays_as_a_graph() {
    let Some(_guard) = exclusive() else { return };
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
    let Some(_guard) = shared() else { return };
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
fn empty_graph_can_be_cloned_and_destroyed() {
    let Some(_guard) = shared() else { return };
    let (mut graph, mut clone) = (null_mut(), null_mut());
    ok!(hipGraphCreate(&mut graph, 0));
    ok!(hipGraphClone(&mut clone, graph));
    ok!(hipGraphDestroy(graph));
    let mut nodes = 1;
    ok!(hipGraphGetNodes(clone, null_mut(), &mut nodes));
    assert_eq!(nodes, 0);
    ok!(hipGraphDestroy(clone));
}

#[test]
fn cooperative_launch_synchronizes_the_grid() {
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = shared() else { return };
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

#[cfg(target_os = "linux")]
#[test]
fn hipfile_private_hooks_resolve_and_reject_invalid_arguments() {
    #[repr(C)]
    union FileHandle {
        fd: c_int,
        pad: [u8; 8],
        opaque: *mut c_void,
    }

    type FileIo = unsafe extern "C" fn(FileHandle, *mut c_void, u64, i64, *mut u64, *mut c_int) -> hipError_t;
    for name in [c"hipAmdFileRead", c"hipAmdFileWrite"] {
        let mut address = null_mut();
        let mut lookup_status = HIP_GET_PROC_ADDRESS_SYMBOL_NOT_FOUND;
        ok!(hipGetProcAddress(name.as_ptr(), &mut address, 70_253_211, 0, &mut lookup_status));
        assert_eq!(lookup_status, HIP_GET_PROC_ADDRESS_SUCCESS);
        assert!(!address.is_null());
        let file_io: FileIo = unsafe { std::mem::transmute(address) };
        let (mut n, mut status) = (99, 99);
        let invalid_address = unsafe { file_io(FileHandle { pad: [0; 8] }, null_mut(), 4096, 0, &mut n, &mut status) };
        assert_eq!((invalid_address, n, status), (hipErrorInvalidValue, 0, 0));

        let mut invalid_fd = FileHandle { pad: [0; 8] };
        invalid_fd.fd = -1;
        let unused_address = std::ptr::without_provenance_mut(4096);
        ok!(file_io(invalid_fd, unused_address, 4096, 0, &mut n, &mut status));
        assert_eq!((n, status), (0, -libc::EBADF));
    }
}

/// Cache and bank configurations as AMD's runtime has them: checked, changing nothing; the `hipCtx` setters and cache
/// query not supported.
#[test]
fn cache_and_bank_configurations_change_nothing() {
    use amdhip64::{
        hipCtxGetCacheConfig, hipCtxGetSharedMemConfig, hipCtxSetCacheConfig, hipCtxSetSharedMemConfig,
        hipDeviceGetSharedMemConfig, hipDeviceSetCacheConfig, hipDeviceSetSharedMemConfig,
    };
    let Some(_guard) = shared() else { return };
    ok!(hipDeviceSetCacheConfig(hipFuncCachePreferL1));
    let mut cfg = hipFuncCachePreferEqual;
    ok!(hipDeviceGetCacheConfig(&mut cfg));
    assert_eq!(cfg, hipFuncCachePreferNone);
    assert_eq!(unsafe { hipDeviceSetCacheConfig(4) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipDeviceGetCacheConfig(null_mut()) }, hipErrorInvalidValue);
    ok!(hipDeviceSetSharedMemConfig(hipSharedMemBankSizeEightByte));
    let mut bank = hipSharedMemBankSizeDefault;
    ok!(hipDeviceGetSharedMemConfig(&mut bank));
    assert_eq!(bank, hipSharedMemBankSizeFourByte);
    assert_eq!(unsafe { hipDeviceSetSharedMemConfig(3) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipCtxGetCacheConfig(&mut cfg) }, hipErrorNotSupported);
    assert_eq!(unsafe { hipCtxSetCacheConfig(hipFuncCachePreferShared) }, hipErrorNotSupported);
    assert_eq!(unsafe { hipCtxSetCacheConfig(4) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipCtxSetSharedMemConfig(hipSharedMemBankSizeFourByte) }, hipErrorNotSupported);
    bank = hipSharedMemBankSizeDefault;
    ok!(hipCtxGetSharedMemConfig(&mut bank));
    assert_eq!(bank, hipSharedMemBankSizeFourByte);
    assert_eq!(unsafe { hipCtxGetSharedMemConfig(null_mut()) }, hipErrorInvalidValue);
}

#[test]
fn peer_and_limit_queries() {
    let Some(_guard) = shared() else { return };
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
    let _guard = lock();
    let name = |id| unsafe { std::ffi::CStr::from_ptr(hipApiName(id)) }.to_str().unwrap();
    assert_eq!(name(3), "hipArray3DCreate");
    assert_eq!(name(449), "hipOccupancyAvailableDynamicSMemPerBlock");
    assert_eq!(name(0), "unknown");
    assert_eq!(name(100_000), "unknown");
}

#[test]
fn textures_are_not_supported_as_on_amd() {
    let Some(_guard) = shared() else { return };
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
    let Some(_guard) = shared() else { return };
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
    ];
    // The HDP flush registers' addresses, written over two ints as CLR does.
    for a in [hipDeviceAttributeHdpMemFlushCntl, hipDeviceAttributeHdpRegFlushCntl] {
        let mut at: *mut u32 = null_mut();
        ok!(amdhip64::hipDeviceGetAttribute((&raw mut at).cast(), a, 0));
        assert!(!at.is_null());
        unsafe { at.write_volatile(1) };
    }
    for a in (0..=92)
        .chain(10000..=10020)
        .filter(|&a| a != hipDeviceAttributeHdpMemFlushCntl && a != hipDeviceAttributeHdpRegFlushCntl)
    {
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
    assert_eq!(get(hipDeviceAttributeWallClockRate), (hipSuccess, 100_000));
    assert_eq!(get(hipDeviceAttributeTotalGlobalMem).1 as usize, p.totalGlobalMem.min(i32::MAX as usize));
    // Registers, XCCs and the chip are the profile's with ZLOCM_ARCH set, the real GPU's (an NVIDIA GPU: one XCC,
    // no AMD chip ID) without; tests/integration/hip_device.rs checks the rest of both.
    if std::env::var("ZLOCM_ARCH").is_ok_and(|a| !a.is_empty()) {
        assert_eq!(p.regsPerBlock, (profile.vgprs * 4 * profile.wave_size) as c_int);
        assert_eq!(p.maxBlocksPerMultiProcessor, p.maxThreadsPerMultiProcessor / p.warpSize);
        let xccs = profile.device.xccs.unwrap_or(1) as c_int;
        assert_eq!(get(hipDeviceAttributeNumberOfXccs), (hipSuccess, xccs));
        let chip = profile.device.pci_chip_id.unwrap_or(0) as c_int;
        assert_eq!(get(hipDeviceAttributePciChipId), (hipSuccess, chip));
    } else {
        assert_eq!(get(hipDeviceAttributeMaxRegistersPerBlock), (hipSuccess, p.regsPerBlock));
        assert_eq!(get(hipDeviceAttributeNumberOfXccs), (hipSuccess, 1));
        assert_eq!(get(hipDeviceAttributePciChipId), (hipSuccess, 0));
    }
    assert_eq!(get(hipDeviceAttributeMaxTexture1DWidth), (hipSuccess, 0));
}

/// Fine-grained memory is reachable from the host as soon as the device's writes are done.
#[test]
fn fine_grained_memory_is_host_coherent() {
    let Some(_guard) = shared() else { return };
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

/// Unloading a module frees its device copy and makes its handles invalid, while a launch made before still runs
/// to its end; a null or unloaded module handle is `hipErrorInvalidResourceHandle` everywhere, as CUDA's
/// `CUDA_ERROR_INVALID_HANDLE`.
#[test]
fn unloading_a_module_frees_it() {
    // Exclusively: no other test may be given the freed addresses meanwhile.
    let Some(_guard) = exclusive() else { return };
    let image: &'static [u8] = Box::leak(basic().to_vec().into_boxed_slice());
    let (mut m, mut f): (hipModule_t, hipFunction_t) = (null_mut(), null_mut());
    ok!(hipModuleLoadData(&mut m, image.as_ptr().cast()));
    ok!(hipModuleGetFunction(&mut f, m, c"add_one".as_ptr()));
    let mut count = 0;
    ok!(hipModuleGetFunctionCount(&mut count, m));
    assert!(count > 1);
    let n = 1 << 20;
    let (mut out, mut inp, mut n_) = (upload(&vec![0f32; n]), upload(&vec![2f32; n]), n as i32);
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n_)];
    let launch = |args: &mut [*mut c_void]| unsafe {
        hipModuleLaunchKernel(f, n as u32 / 256, 1, 1, 256, 1, 1, 0, null_mut(), args.as_mut_ptr(), null_mut())
    };
    assert_eq!(launch(&mut args), hipSuccess);
    // A second kernel of the module, launched too: the unload waits for both.
    let mut saxpy = null_mut();
    ok!(hipModuleGetFunction(&mut saxpy, m, c"saxpy".as_ptr()));
    let (mut a, mut x, mut y, mut n2) = (2f32, upload(&vec![1f32; n]), upload(&vec![1f32; n]), n as i32);
    let mut saxpy_args = [arg(&mut a), arg(&mut x), arg(&mut y), arg(&mut n2)];
    ok!(hipModuleLaunchKernel(
        saxpy,
        n as u32 / 256,
        1,
        1,
        256,
        1,
        1,
        0,
        null_mut(),
        saxpy_args.as_mut_ptr(),
        null_mut()
    ));
    // The kernel descriptor is a symbol of the code object, in its device copy.
    let (mut code, mut size) = (null_mut(), 0);
    ok!(hipModuleGetGlobal(&mut code, &mut size, m, c"add_one.kd".as_ptr()));
    let memory_type = |p: *mut c_void| {
        let mut a = hipPointerAttribute_t::default();
        ok!(hipPointerGetAttributes(&mut a, p));
        a.type_
    };
    assert_eq!(memory_type(code), hipMemoryTypeDevice);
    ok!(hipModuleUnload(m));
    ok!(hipDeviceSynchronize());
    let got: Vec<f32> = download(out, n);
    assert!(got.iter().all(|&v| v == 3.0), "the launch before the unload ran: {:?}", &got[..4]);
    let got: Vec<f32> = download(y, n);
    assert!(got.iter().all(|&v| v == 3.0), "the other launch before the unload ran: {:?}", &got[..4]);
    ok!(hipFree(x));
    assert_eq!(memory_type(code), hipMemoryTypeUnregistered, "the device copy is freed");
    assert_eq!(launch(&mut args), hipErrorInvalidResourceHandle);
    let mut g = null_mut();
    assert_eq!(unsafe { hipModuleGetFunction(&mut g, m, c"add_one".as_ptr()) }, hipErrorInvalidResourceHandle);
    assert_eq!(unsafe { hipModuleGetFunctionCount(&mut count, null_mut()) }, hipErrorInvalidResourceHandle);
    assert_eq!(unsafe { hipModuleUnload(m) }, hipErrorInvalidResourceHandle);
    assert_eq!(unsafe { hipModuleUnload(null_mut()) }, hipErrorInvalidResourceHandle);
    unsafe { hipGetLastError() };
    ok!(hipFree(inp));
}

#[test]
fn rejected_module_files_do_not_prevent_repeated_loads() {
    let Some(_guard) = exclusive() else { return };
    let temp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(temp).unwrap();
    let path = temp.join(format!("loader-{}.co", std::process::id()));
    let filename = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    let mut bad_metadata = basic().to_vec();
    let offset = b".offset";
    let value = bad_metadata.windows(offset.len()).position(|w| w == offset).unwrap() + offset.len();
    assert_eq!(bad_metadata[value], 0);
    bad_metadata[value] = 0xff;

    let mut module = null_mut();
    for bytes in [&basic()[..64], &bad_metadata] {
        std::fs::write(&path, bytes).unwrap();
        let status = unsafe { amdhip64::hipModuleLoad(&mut module, filename.as_ptr()) };
        std::fs::remove_file(&path).unwrap();
        assert_eq!(status, hipErrorInvalidImage);
        assert!(module.is_null());
    }
    unsafe { hipGetLastError() };

    let valid = if gfx1250() { include_bytes!("../data/offload-gfx1250.bin").as_slice() } else { basic() };
    for _ in 0..8 {
        std::fs::write(&path, valid).unwrap();
        let status = unsafe { amdhip64::hipModuleLoad(&mut module, filename.as_ptr()) };
        std::fs::remove_file(&path).unwrap();
        assert_eq!(status, hipSuccess);
        let (mut code, mut size) = (null_mut(), 0);
        ok!(hipModuleGetGlobal(&mut code, &mut size, module, c"add_one.kd".as_ptr()));
        assert_eq!(size, 64);
        let mut attributes = hipPointerAttribute_t::default();
        ok!(hipPointerGetAttributes(&mut attributes, code));
        assert_eq!(attributes.type_, hipMemoryTypeDevice);
        ok!(hipModuleUnload(module));
        ok!(hipPointerGetAttributes(&mut attributes, code));
        assert_eq!(attributes.type_, hipMemoryTypeUnregistered);
    }
}

fn graph_module() -> (hipModule_t, hipFunction_t, *mut c_void) {
    let (mut m, mut f): (hipModule_t, hipFunction_t) = (null_mut(), null_mut());
    ok!(hipModuleLoadData(&mut m, basic().as_ptr().cast()));
    ok!(hipModuleGetFunction(&mut f, m, c"add_one".as_ptr()));
    let (mut code, mut size) = (null_mut(), 0);
    ok!(hipModuleGetGlobal(&mut code, &mut size, m, c"add_one.kd".as_ptr()));
    (m, f, code)
}

fn module_memory_type(p: *mut c_void) -> hipMemoryType {
    let mut a = hipPointerAttribute_t::default();
    ok!(hipPointerGetAttributes(&mut a, p));
    a.type_
}

fn wait_for_module_release(code: *mut c_void) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while module_memory_type(code) == hipMemoryTypeDevice {
        assert!(std::time::Instant::now() < deadline, "the graph's code object is still allocated");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(module_memory_type(code), hipMemoryTypeUnregistered);
}

/// Both explicit nodes and captures keep the code alive through clones, executable destruction and queued work.
#[test]
fn graph_kernels_outlive_their_module() {
    let Some(_guard) = exclusive() else { return };
    for capture in [false, true] {
        for nested in [false, true] {
            check_graph_module_lifetime(capture, nested);
        }
    }
}

fn check_graph_module_lifetime(capture: bool, nested: bool) {
    let (m, f, code) = graph_module();
    let n = 4096;
    let (mut out, mut inp, mut n_) = (upload(&vec![0f32; n]), upload(&vec![2f32; n]), n as i32);
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n_)];
    let groups = n as u32 / 256;
    let (mut graph, mut stream) = (null_mut(), null_mut());
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));
    if capture {
        ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeThreadLocal));
        ok!(hipModuleLaunchKernel(f, groups, 1, 1, 256, 1, 1, 0, stream, args.as_mut_ptr(), null_mut()));
        ok!(hipStreamEndCapture(stream, &mut graph));
    } else {
        let mut node = null_mut();
        ok!(hipGraphCreate(&mut graph, 0));
        let params = hipKernelNodeParams {
            blockDim: dim3 { x: 256, y: 1, z: 1 },
            extra: null_mut(),
            func: f.cast(),
            gridDim: dim3 { x: groups, y: 1, z: 1 },
            kernelParams: args.as_mut_ptr(),
            sharedMemBytes: 0,
        };
        ok!(hipGraphAddKernelNode(&mut node, graph, null(), 0, &params));
    }
    if nested {
        let mut parent = null_mut();
        let mut child = null_mut();
        ok!(hipGraphCreate(&mut parent, 0));
        ok!(hipGraphAddChildGraphNode(&mut child, parent, null(), 0, graph));
        ok!(hipGraphDestroy(graph));
        graph = parent;
    }
    let (mut clone, mut exec) = (null_mut(), null_mut());
    ok!(hipGraphClone(&mut clone, graph));
    ok!(hipGraphDestroy(graph));
    ok!(hipModuleUnload(m));
    assert_eq!(
        unsafe { hipModuleLaunchKernel(f, groups, 1, 1, 256, 1, 1, 0, stream, args.as_mut_ptr(), null_mut()) },
        hipErrorInvalidResourceHandle,
        "retaining code for a graph does not retain the public function handle",
    );
    assert_eq!(module_memory_type(code), hipMemoryTypeDevice, "the clone owns the code object");
    ok!(hipGraphInstantiate(&mut exec, clone, null_mut(), null_mut(), 0));
    ok!(hipGraphDestroy(clone));
    assert_eq!(module_memory_type(code), hipMemoryTypeDevice, "the executable owns the code object");
    for _ in 0..3 {
        ok!(hipGraphLaunch(exec, stream));
    }
    ok!(hipGraphExecDestroy(exec));
    ok!(hipStreamSynchronize(stream));
    wait_for_module_release(code);
    let got: Vec<f32> = download(out, n);
    assert!(got.iter().all(|&v| v == 3.0), "{:?}", &got[..4]);
    ok!(hipFree(inp));
    ok!(hipStreamDestroy(stream));
}

#[test]
fn graph_node_edits_keep_the_replacement_module() {
    let Some(_guard) = exclusive() else { return };
    for update_exec in [false, true] {
        check_graph_node_edit(update_exec);
    }
}

#[derive(Default)]
struct GraphGate {
    open: AtomicBool,
    timed_out: AtomicBool,
}

unsafe extern "C" fn hold_graph_stream(data: *mut c_void) {
    // SAFETY: the test donates one Arc reference to the host callback.
    let gate = unsafe { Arc::from_raw(data.cast::<GraphGate>()) };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !gate.open.load(Ordering::Acquire) {
        if std::time::Instant::now() >= deadline {
            gate.timed_out.store(true, Ordering::Release);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn check_graph_node_edit(update_exec: bool) {
    let (original, old_f, old_code) = graph_module();
    let (replacement, new_f, new_code) = graph_module();
    let n = 256;
    let (mut out, mut inp, mut n_) = (upload(&[0f32; 256]), upload(&[2f32; 256]), n as i32);
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n_)];
    let mut params = hipKernelNodeParams {
        blockDim: dim3 { x: 256, y: 1, z: 1 },
        extra: null_mut(),
        func: old_f.cast(),
        gridDim: dim3 { x: 1, y: 1, z: 1 },
        kernelParams: args.as_mut_ptr(),
        sharedMemBytes: 0,
    };
    let (mut graph, mut node, mut exec) = (null_mut(), null_mut(), null_mut());
    ok!(hipGraphCreate(&mut graph, 0));
    ok!(hipGraphAddKernelNode(&mut node, graph, null(), 0, &params));
    params.func = new_f.cast();
    if update_exec {
        ok!(hipGraphInstantiate(&mut exec, graph, null_mut(), null_mut(), 0));
        ok!(hipGraphExecKernelNodeSetParams(exec, node, &params));
    } else {
        ok!(amdhip64::hipGraphKernelNodeSetParams(node, &params));
        ok!(hipGraphInstantiate(&mut exec, graph, null_mut(), null_mut(), 0));
    }
    ok!(hipModuleUnload(original));
    ok!(hipModuleUnload(replacement));
    ok!(hipGraphDestroy(graph));

    let mut stream = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));
    assert_eq!(module_memory_type(new_code), hipMemoryTypeDevice);
    // Keep the three launches pending until after the executable is destroyed.
    let gate = Arc::new(GraphGate::default());
    let callback = Arc::into_raw(gate.clone()).cast_mut().cast();
    ok!(hipLaunchHostFunc(stream, Some(hold_graph_stream), callback));
    for _ in 0..3 {
        ok!(hipGraphLaunch(exec, stream));
    }
    ok!(hipGraphExecDestroy(exec));
    gate.open.store(true, Ordering::Release);
    ok!(hipStreamSynchronize(stream));
    assert!(!gate.timed_out.load(Ordering::Acquire), "destroying the executable waited for its pending graph");
    wait_for_module_release(new_code);
    wait_for_module_release(old_code);
    let got: Vec<f32> = download(out, n);
    assert!(got.iter().all(|&v| v == 3.0));
    ok!(hipFree(inp));
    ok!(hipStreamDestroy(stream));
}

#[test]
fn graph_exec_update_releases_replaced_modules() {
    use amdhip64::hipGraphExecUpdate;

    let Some(_guard) = exclusive() else { return };
    let (original, old_f, old_code) = graph_module();
    let (edited, edited_f, edited_code) = graph_module();
    let (replacement, new_f, new_code) = graph_module();
    let n = 256;
    let (mut out, mut inp, mut n_arg) = (upload(&[0f32; 256]), upload(&[2f32; 256]), n as i32);
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n_arg)];
    let mut params = |f: hipFunction_t| hipKernelNodeParams {
        blockDim: dim3 { x: n as u32, y: 1, z: 1 },
        func: f.cast(),
        gridDim: dim3 { x: 1, y: 1, z: 1 },
        kernelParams: args.as_mut_ptr(),
        ..Default::default()
    };
    let mut make_graph = |f| {
        let (mut graph, mut node) = (null_mut(), null_mut());
        ok!(hipGraphCreate(&mut graph, 0));
        ok!(hipGraphAddKernelNode(&mut node, graph, null(), 0, &params(f)));
        (graph, node)
    };
    let (source, node) = make_graph(old_f);
    let (update, _) = make_graph(new_f);
    let (mut exec, mut stream) = (null_mut(), null_mut());
    ok!(hipGraphInstantiate(&mut exec, source, null_mut(), null_mut(), 0));
    ok!(hipGraphExecKernelNodeSetParams(exec, node, &params(edited_f)));
    ok!(hipModuleUnload(original));
    ok!(hipModuleUnload(edited));
    ok!(hipModuleUnload(replacement));
    ok!(hipGraphDestroy(source));
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));

    let gate = Arc::new(GraphGate::default());
    let callback = Arc::into_raw(gate.clone()).cast_mut().cast();
    ok!(hipLaunchHostFunc(stream, Some(hold_graph_stream), callback));
    ok!(hipGraphLaunch(exec, stream));
    let mut result = hipGraphExecUpdateError;
    ok!(hipGraphExecUpdate(exec, update, null_mut(), &mut result));
    assert_eq!(result, hipGraphExecUpdateSuccess);
    ok!(hipGraphDestroy(update));
    assert_eq!(module_memory_type(edited_code), hipMemoryTypeDevice, "the old replay is pending");
    gate.open.store(true, Ordering::Release);
    ok!(hipStreamSynchronize(stream));
    assert!(!gate.timed_out.load(Ordering::Acquire), "updating the executable waited for its pending replay");
    wait_for_module_release(edited_code);
    wait_for_module_release(old_code);
    assert_eq!(module_memory_type(new_code), hipMemoryTypeDevice);
    ok!(hipMemsetAsync(out, 0, n * size_of::<f32>(), stream));
    ok!(hipGraphLaunch(exec, stream));
    ok!(hipStreamSynchronize(stream));
    let got: Vec<f32> = download(out, n);
    assert!(got.iter().all(|&v| v == 3.0));
    ok!(hipGraphExecDestroy(exec));
    wait_for_module_release(new_code);
    ok!(hipFree(inp));
    ok!(hipStreamDestroy(stream));
}

/// A cooperative launch on several devices, as AMD's runtime makes it: grid k on device k (here the one device),
/// unless the flags say otherwise waiting on the host for the work before it on every stream and for its kernels
/// after; refusing more entries than devices, a null stream and mismatched sizes.
#[test]
fn multi_device_launches_wait_on_the_host() {
    // Exclusively: a stream is held back for a while.
    let Some(_guard) = exclusive() else { return };
    let f = function_in(cooperative(), "grid_total");
    let mut gate: *mut c_void = null_mut();
    ok!(hipHostMalloc(&mut gate, 4, 0));
    let mut a: hipStream_t = null_mut();
    ok!(hipStreamCreateWithFlags(&mut a, hipStreamNonBlocking));
    let (mut counter, mut out) = (upload(&[0i32]), upload(&vec![0i32; 64]));
    let mut args = [arg(&mut counter), arg(&mut out)];
    let params = |s, args: &mut [*mut c_void]| hipFunctionLaunchParams {
        function: f,
        gridDimX: 1,
        gridDimY: 1,
        gridDimZ: 1,
        blockDimX: 64,
        blockDimY: 1,
        blockDimZ: 1,
        sharedMemBytes: 0,
        hStream: s,
        kernelParams: args.as_mut_ptr(),
    };
    let mut n = 0;
    ok!(hipGetDeviceCount(&mut n));
    let mut list = vec![params(a, &mut args); n as usize + 1];
    assert_eq!(
        unsafe { hipModuleLaunchCooperativeKernelMultiDevice(list.as_mut_ptr(), n as u32 + 1, 0) },
        hipErrorInvalidValue
    );
    list[0].hStream = null_mut();
    assert_eq!(
        unsafe { hipModuleLaunchCooperativeKernelMultiDevice(list.as_mut_ptr(), 1, 0) },
        hipErrorInvalidResourceHandle
    );
    assert_eq!(unsafe { hipModuleLaunchCooperativeKernelMultiDevice(list.as_mut_ptr(), 1, 4) }, hipErrorInvalidValue);
    // How long the launch takes when `a` waits on a gate the host opens after 300 ms.
    let gate_addr = gate as usize;
    let mut returns_after = |flags| {
        let g = gate_addr as *mut u32;
        unsafe { g.write_volatile(0) };
        ok!(hipStreamWaitValue32(a, g.cast(), 1, hipStreamWaitValueEq, u32::MAX));
        let opener = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            unsafe { (gate_addr as *mut u32).write_volatile(1) };
        });
        let start = std::time::Instant::now();
        let mut list = [params(a, &mut args)];
        ok!(hipModuleLaunchCooperativeKernelMultiDevice(list.as_mut_ptr(), 1, flags));
        let took = start.elapsed();
        opener.join().unwrap();
        ok!(hipStreamSynchronize(a));
        took
    };
    let wait = std::time::Duration::from_millis(250);
    assert!(returns_after(0) >= wait, "both waits");
    assert!(returns_after(hipCooperativeLaunchMultiDeviceNoPostSync) >= wait, "the wait before");
    assert!(returns_after(hipCooperativeLaunchMultiDeviceNoPreSync) >= wait, "the wait after");
    let neither = hipCooperativeLaunchMultiDeviceNoPreSync | hipCooperativeLaunchMultiDeviceNoPostSync;
    assert!(returns_after(neither) < wait, "no wait");
    // Each of the four launches' one workgroup added 1 before the grid barrier.
    let got: Vec<i32> = download(out, 64);
    assert!(got.iter().all(|&v| v == 4), "{:?}", &got[..4]);
    ok!(hipStreamDestroy(a));
    ok!(hipHostFree(gate));
    ok!(hipFree(counter));
}

/// With `hipEnablePerThreadDefaultStream`, a function's address is that of its `_spt` form when it has one.
#[test]
fn proc_addresses_follow_the_default_stream() {
    let _guard = lock();
    let per_thread = hipEnablePerThreadDefaultStream as u64;
    let proc = |name: &CStr, flags| {
        let mut p = null_mut();
        ok!(hipGetProcAddress(name.as_ptr(), &mut p, 0, flags, null_mut()));
        p
    };
    let entry = |name: &CStr, flags| {
        let mut p = null_mut();
        ok!(hipGetDriverEntryPoint(name.as_ptr(), &mut p, flags, null_mut()));
        p
    };
    let spt = proc(c"hipMemcpy_spt", 0);
    assert_ne!(proc(c"hipMemcpy", 0), spt);
    assert_eq!(proc(c"hipMemcpy", per_thread), spt);
    assert_eq!(proc(c"hipMemcpy", hipEnableLegacyStream as u64), proc(c"hipMemcpy", 0));
    assert_eq!(proc(c"hipMalloc", per_thread), proc(c"hipMalloc", 0));
    assert_eq!(entry(c"hipMemcpy", per_thread), spt);
    assert_eq!(entry(c"hipMemcpy", 0), proc(c"hipMemcpy", 0));
}

/// A memcpy node's parameters set through the driver-style call are its parameters from then on.
#[test]
fn memcpy_node_parameters_set_by_the_driver_call() {
    let Some(_guard) = shared() else { return };
    let host = [7u8; 64];
    let dev = upload(&[0u8; 64]);
    let mut graph: hipGraph_t = null_mut();
    ok!(hipGraphCreate(&mut graph, 0));
    let mut node: hipGraphNode_t = null_mut();
    ok!(hipGraphAddMemcpyNode1D(&mut node, graph, null(), 0, dev, host.as_ptr().cast(), 64, hipMemcpyHostToDevice));
    let mut p = hipMemcpy3DParms::default();
    ok!(hipGraphMemcpyNodeGetParams(node, &mut p));
    assert_eq!(p.extent.width, 64);
    let drv = HIP_MEMCPY3D {
        srcMemoryType: hipMemoryTypeHost,
        srcHost: host.as_ptr().cast(),
        srcPitch: 32,
        dstMemoryType: hipMemoryTypeDevice,
        dstDevice: dev,
        dstPitch: 32,
        WidthInBytes: 32,
        Height: 1,
        Depth: 1,
        ..Default::default()
    };
    ok!(hipDrvGraphMemcpyNodeSetParams(node, &drv));
    // The runtime-style parameters given before are not the node's any more: CUDA's are read back.
    ok!(hipGraphMemcpyNodeGetParams(node, &mut p));
    assert_eq!((p.extent.width, p.dstPtr.ptr, p.kind), (32, dev, hipMemcpyDefault));
    let mut back = HIP_MEMCPY3D::default();
    ok!(hipDrvGraphMemcpyNodeGetParams(node, &mut back));
    assert_eq!((back.WidthInBytes, back.dstMemoryType), (32, hipMemoryTypeDevice));
    let mut exec: hipGraphExec_t = null_mut();
    ok!(hipGraphInstantiate(&mut exec, graph, null_mut(), null_mut(), 0));
    ok!(hipGraphLaunch(exec, null_mut()));
    ok!(hipStreamSynchronize(null_mut()));
    let got: Vec<u8> = download(dev, 64);
    assert_eq!((&got[..32], &got[32..]), (&[7u8; 32][..], &[0u8; 32][..]));
    ok!(hipGraphExecDestroy(exec));
    ok!(hipGraphDestroy(graph));
}

/// The functions CLR refuses while this thread captures in global or thread-local mode, or any thread in global
/// mode (`!hip::tls.capture_streams_.empty() || !g_captureStreams.empty()`), each with valid arguments: refused all
/// (`refused`), or accepted all, with what they made released. Called in relaxed mode, so that `hipMallocManaged` and
/// `hipMemAdvise` pass the mode-dependent check before this one, which would invalidate the capture
/// (tests/integration/hip_capture.rs).
fn all_refused(refused: bool) {
    use amdhip64::{
        hipDestroySurfaceObject, hipDeviceSetCacheConfig, hipDeviceSetMemPool, hipDeviceSetSharedMemConfig,
        hipMemAdvise_v2, hipThreadExchangeStreamCaptureMode,
    };
    let mut mode = hipStreamCaptureModeRelaxed;
    ok!(hipThreadExchangeStreamCaptureMode(&mut mode));
    let props = hipMemPoolProps {
        allocType: hipMemAllocationTypePinned,
        location: hipMemLocation { type_: hipMemLocationTypeDevice, id: 0 },
        ..Default::default()
    };
    let mut pool: hipMemPool_t = null_mut();
    let mut default_pool: hipMemPool_t = null_mut();
    ok!(hipDeviceGetDefaultMemPool(&mut default_pool, 0));
    let mut managed: *mut c_void = null_mut();
    let device = hipMemLocation { type_: hipMemLocationTypeDevice, id: 0 };
    // Where a refused call made nothing, the next is given another valid argument, which it does not reach.
    let advised = |m: *mut c_void| if m.is_null() { default_pool.cast() } else { m };
    // SAFETY: valid arguments.
    let results = unsafe {
        [
            ("hipDeviceSetCacheConfig", hipDeviceSetCacheConfig(hipFuncCachePreferNone)),
            ("hipDeviceSetSharedMemConfig", hipDeviceSetSharedMemConfig(hipSharedMemBankSizeFourByte)),
            ("hipDeviceSetMemPool", hipDeviceSetMemPool(0, default_pool)),
            ("hipMemPoolCreate", hipMemPoolCreate(&mut pool, &props)),
            ("hipMemPoolDestroy", hipMemPoolDestroy(if pool.is_null() { default_pool } else { pool })),
            ("hipMallocManaged", hipMallocManaged(&mut managed, 256, hipMemAttachGlobal)),
            ("hipMemAdvise", hipMemAdvise(advised(managed), 256, hipMemAdviseSetReadMostly, 0)),
            ("hipMemAdvise_v2", hipMemAdvise_v2(advised(managed), 256, hipMemAdviseUnsetReadMostly, device)),
            ("hipDestroySurfaceObject", hipDestroySurfaceObject(8usize as hipSurfaceObject_t)),
        ]
    };
    for (name, r) in results {
        if refused {
            assert_eq!(r, hipErrorStreamCaptureUnsupported, "{name}");
        } else if name == "hipDestroySurfaceObject" {
            assert_eq!(r, hipErrorInvalidValue, "{name}");
        } else {
            assert_eq!(r, hipSuccess, "{name}");
        }
    }
    ok!(hipThreadExchangeStreamCaptureMode(&mut mode));
    if !managed.is_null() {
        ok!(hipFree(managed));
    }
}

/// `stream` still captures: refusing a call left its capture valid, as CLR's check does.
fn still_capturing(stream: hipStream_t) {
    let mut status = 0;
    ok!(hipStreamIsCapturing(stream, &mut status));
    assert_eq!(status, hipStreamCaptureStatusActive);
}

/// As CLR: a capture in global mode refuses the device configuration setters, pool and managed-memory functions on
/// every thread, whatever its capture mode, and leaves the capture valid; once it ends they are accepted.
#[test]
fn global_capture_refuses_device_configuration() {
    use amdhip64::{hipDeviceSetCacheConfig, hipGraphDestroy, hipThreadExchangeStreamCaptureMode};
    let Some(_guard) = exclusive() else { return };
    ok!(hipDeviceSetCacheConfig(hipFuncCachePreferNone));
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, 1));
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeGlobal));
    all_refused(true);
    still_capturing(stream);
    std::thread::spawn(|| {
        all_refused(true);
        let mut mode = hipStreamCaptureModeRelaxed;
        ok!(hipThreadExchangeStreamCaptureMode(&mut mode));
        assert_eq!(unsafe { hipDeviceSetCacheConfig(hipFuncCachePreferNone) }, hipErrorStreamCaptureUnsupported);
        ok!(hipThreadExchangeStreamCaptureMode(&mut mode));
    })
    .join()
    .unwrap();
    still_capturing(stream);
    let mut graph: hipGraph_t = null_mut();
    ok!(hipStreamEndCapture(stream, &mut graph));
    ok!(hipGraphDestroy(graph));
    ok!(hipDeviceSetCacheConfig(hipFuncCachePreferNone));
    ok!(amdhip64::hipDeviceSetSharedMemConfig(hipSharedMemBankSizeFourByte));
    ok!(hipStreamDestroy(stream));
}

/// As CLR: a capture in thread-local mode refuses them on its own thread only, a relaxed one on none.
#[test]
fn thread_local_and_relaxed_captures_refuse_on_their_thread_only() {
    use amdhip64::{hipDeviceSetCacheConfig, hipDeviceSetSharedMemConfig, hipGraphDestroy};
    let Some(_guard) = exclusive() else { return };
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, 1));
    let mut graph: hipGraph_t = null_mut();
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeThreadLocal));
    assert_eq!(unsafe { hipDeviceSetCacheConfig(hipFuncCachePreferNone) }, hipErrorStreamCaptureUnsupported);
    assert_eq!(unsafe { hipDeviceSetSharedMemConfig(hipSharedMemBankSizeDefault) }, hipErrorStreamCaptureUnsupported);
    std::thread::spawn(|| {
        ok!(hipDeviceSetCacheConfig(hipFuncCachePreferNone));
        ok!(hipDeviceSetSharedMemConfig(hipSharedMemBankSizeDefault));
    })
    .join()
    .unwrap();
    still_capturing(stream);
    ok!(hipStreamEndCapture(stream, &mut graph));
    ok!(hipGraphDestroy(graph));
    ok!(hipDeviceSetCacheConfig(hipFuncCachePreferNone));
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeRelaxed));
    ok!(hipDeviceSetCacheConfig(hipFuncCachePreferNone));
    ok!(hipDeviceSetSharedMemConfig(hipSharedMemBankSizeDefault));
    ok!(hipStreamEndCapture(stream, &mut graph));
    ok!(hipGraphDestroy(graph));
    // Invalid arguments come first, as in CLR.
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeGlobal));
    assert_eq!(unsafe { hipDeviceSetCacheConfig(4) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipDeviceSetSharedMemConfig(3) }, hipErrorInvalidValue);
    ok!(hipStreamEndCapture(stream, &mut graph));
    ok!(hipGraphDestroy(graph));
    all_refused(false);
    ok!(hipStreamDestroy(stream));
}

/// A capture another call invalidated (an allocation in global mode) ends with `hipErrorStreamCaptureInvalidated`,
/// and refuses nothing after.
#[test]
fn an_invalidated_capture_ends_too() {
    use amdhip64::{hipDeviceSetCacheConfig, hipMalloc};
    let Some(_guard) = exclusive() else { return };
    let (module, f, code) = graph_module();
    let (mut out, mut inp, mut n) = (upload(&[0f32; 256]), upload(&[2f32; 256]), 256i32);
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n)];
    let mut stream: hipStream_t = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, 1));
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeGlobal));
    ok!(hipModuleLaunchKernel(f, 1, 1, 1, 256, 1, 1, 0, stream, args.as_mut_ptr(), null_mut()));
    let mut p = null_mut();
    assert_eq!(unsafe { hipMalloc(&mut p, 256) }, hipErrorStreamCaptureUnsupported);
    let mut status = 0;
    ok!(hipStreamIsCapturing(stream, &mut status));
    assert_eq!(status, hipStreamCaptureStatusInvalidated);
    assert_eq!(unsafe { hipDeviceSetCacheConfig(hipFuncCachePreferNone) }, hipErrorStreamCaptureUnsupported);
    let mut graph: hipGraph_t = null_mut();
    assert_eq!(unsafe { hipStreamEndCapture(stream, &mut graph) }, hipErrorStreamCaptureInvalidated);
    assert!(graph.is_null());
    ok!(hipModuleUnload(module));
    wait_for_module_release(code);
    let got: Vec<f32> = download(out, n as usize);
    assert!(got.iter().all(|&v| v == 0.0));
    ok!(hipFree(inp));
    ok!(hipDeviceSetCacheConfig(hipFuncCachePreferNone));
    ok!(hipStreamDestroy(stream));
}

/// As CLR: one of the three capture modes, exchanged for the thread's.
#[test]
fn capture_mode_exchange_checks_the_mode() {
    use amdhip64::hipThreadExchangeStreamCaptureMode;
    let Some(_guard) = shared() else { return };
    assert_eq!(unsafe { hipThreadExchangeStreamCaptureMode(null_mut()) }, hipErrorInvalidValue);
    let mut mode = 3;
    assert_eq!(unsafe { hipThreadExchangeStreamCaptureMode(&mut mode) }, hipErrorInvalidValue);
    mode = hipStreamCaptureModeThreadLocal;
    ok!(hipThreadExchangeStreamCaptureMode(&mut mode));
    assert_eq!(mode, hipStreamCaptureModeGlobal);
    ok!(hipThreadExchangeStreamCaptureMode(&mut mode));
    assert_eq!(mode, hipStreamCaptureModeThreadLocal);
}

/// The context API as CLR's hip_context.cpp has it: a per-thread context stack apart from the current device
/// (`hipCtxCreate` and `hipCtxPopCurrent` leave it), synchronization, flags and API version not supported, peer
/// access through a context a no-op.
#[test]
fn context_api_as_clr() {
    use amdhip64::{
        hipCtxCreate, hipCtxDestroy, hipCtxDisablePeerAccess, hipCtxEnablePeerAccess, hipCtxGetApiVersion,
        hipCtxGetCurrent, hipCtxGetDevice, hipCtxGetFlags, hipCtxPopCurrent, hipCtxPushCurrent, hipCtxSetCurrent,
        hipCtxSynchronize, hipDevicePrimaryCtxGetState, hipDevicePrimaryCtxRetain, hipGetDeviceCount,
        hipGetDeviceFlags,
    };
    let Some(_guard) = shared() else { return };
    assert_eq!(unsafe { hipCtxSynchronize() }, hipErrorNotSupported);
    let mut flags = 7;
    assert_eq!(unsafe { hipCtxGetFlags(&mut flags) }, hipErrorNotSupported);
    assert_eq!(flags, 7);
    let mut version = 0;
    assert_eq!(unsafe { hipCtxGetApiVersion(null_mut(), &mut version) }, hipErrorNotSupported);
    assert_eq!(version, 0);
    ok!(hipCtxEnablePeerAccess(null_mut(), 0));
    ok!(hipCtxDisablePeerAccess(null_mut()));

    let mut count = 0;
    ok!(hipGetDeviceCount(&mut count));
    let mut primary: hipCtx_t = null_mut();
    assert_eq!(unsafe { hipDevicePrimaryCtxRetain(null_mut(), count) }, hipErrorInvalidDevice);
    assert_eq!(unsafe { hipDevicePrimaryCtxRetain(null_mut(), 0) }, hipErrorInvalidValue);
    ok!(hipDevicePrimaryCtxRetain(&mut primary, 0));
    let (mut state_flags, mut active) = (9, 0);
    ok!(hipDevicePrimaryCtxGetState(0, &mut state_flags, &mut active));
    assert_eq!((state_flags, active), (0, 1));
    ok!(hipDevicePrimaryCtxGetState(0, null_mut(), null_mut()));
    assert_eq!(unsafe { hipDevicePrimaryCtxGetState(count, null_mut(), null_mut()) }, hipErrorInvalidDevice);

    // The stack starts empty on a new thread.
    let mut c: hipCtx_t = null_mut();
    assert_eq!(unsafe { hipCtxPopCurrent(&mut c) }, hipErrorInvalidContext);
    let mut device_flags = 0;
    ok!(hipGetDeviceFlags(&mut device_flags));
    assert_eq!(unsafe { hipCtxCreate(&mut c, device_flags, count) }, hipErrorInvalidValue);
    assert_eq!(unsafe { hipCtxCreate(&mut c, device_flags, -1) }, hipErrorInvalidValue);
    ok!(hipCtxCreate(&mut c, device_flags, 0));
    assert_eq!(c, primary);
    let mut popped: hipCtx_t = null_mut();
    ok!(hipCtxPopCurrent(&mut popped));
    assert_eq!(popped, primary);
    assert_eq!(unsafe { hipCtxPopCurrent(null_mut()) }, hipErrorInvalidContext);

    assert_eq!(unsafe { hipCtxPushCurrent(null_mut()) }, hipErrorInvalidContext);
    ok!(hipCtxPushCurrent(primary));
    let mut current: hipCtx_t = null_mut();
    ok!(hipCtxGetCurrent(&mut current));
    assert_eq!(current, primary);
    let mut device = -1;
    ok!(hipCtxGetDevice(&mut device));
    assert_eq!(device, 0);
    ok!(hipCtxPopCurrent(null_mut()));

    // hipCtxSetCurrent replaces the top, or pushes onto an empty stack; null pops.
    ok!(hipCtxSetCurrent(primary));
    ok!(hipCtxSetCurrent(primary));
    ok!(hipCtxPopCurrent(null_mut()));
    assert_eq!(unsafe { hipCtxPopCurrent(null_mut()) }, hipErrorInvalidContext);
    ok!(hipCtxPushCurrent(primary));
    ok!(hipCtxSetCurrent(null_mut()));
    assert_eq!(unsafe { hipCtxPopCurrent(null_mut()) }, hipErrorInvalidContext);
    ok!(hipCtxSetCurrent(null_mut()));

    // hipCtxDestroy pops the context when on top only.
    assert_eq!(unsafe { hipCtxDestroy(null_mut()) }, hipErrorInvalidValue);
    ok!(hipCtxCreate(&mut c, device_flags, 0));
    ok!(hipCtxDestroy(c));
    assert_eq!(unsafe { hipCtxPopCurrent(null_mut()) }, hipErrorInvalidContext);
    ok!(hipCtxDestroy(c));
}
