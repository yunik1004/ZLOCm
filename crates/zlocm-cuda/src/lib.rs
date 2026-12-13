//! The CUDA driver API functions zlocm uses, resolved from `libcuda.so.1` on first use. Types follow `cuda.h`;
//! names are the exported symbols (`_v2` where the header maps to one).
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::sync::OnceLock;

pub type CUresult = c_int;
pub type CUdevice = c_int;
pub type CUdeviceptr = u64;
pub type CUcontext = *mut c_void;
pub type CUstream = *mut c_void;
pub type CUevent = *mut c_void;
pub type CUmodule = *mut c_void;
pub type CUfunction = *mut c_void;
pub type CUlinkState = *mut c_void;
pub type CUmemoryPool = *mut c_void;
pub type CUgraph = *mut c_void;
pub type CUgraphNode = *mut c_void;
pub type CUgraphExec = *mut c_void;
pub type CUuserObject = *mut c_void;
pub type CUarray = *mut c_void;

/// `CUmemorytype`.
pub mod memory_type {
    use std::ffi::c_uint;
    pub const HOST: c_uint = 1;
    pub const DEVICE: c_uint = 2;
    pub const ARRAY: c_uint = 3;
    pub const UNIFIED: c_uint = 4;
}

/// `CUDA_MEMCPY2D`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Memcpy2D {
    pub src_x_in_bytes: usize,
    pub src_y: usize,
    pub src_memory_type: c_uint,
    pub src_host: *const c_void,
    pub src_device: CUdeviceptr,
    pub src_array: CUarray,
    pub src_pitch: usize,
    pub dst_x_in_bytes: usize,
    pub dst_y: usize,
    pub dst_memory_type: c_uint,
    pub dst_host: *mut c_void,
    pub dst_device: CUdeviceptr,
    pub dst_array: CUarray,
    pub dst_pitch: usize,
    pub width_in_bytes: usize,
    pub height: usize,
}

/// `CUDA_MEMCPY3D`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Memcpy3D {
    pub src_x_in_bytes: usize,
    pub src_y: usize,
    pub src_z: usize,
    pub src_lod: usize,
    pub src_memory_type: c_uint,
    pub src_host: *const c_void,
    pub src_device: CUdeviceptr,
    pub src_array: CUarray,
    pub reserved0: *mut c_void,
    pub src_pitch: usize,
    pub src_height: usize,
    pub dst_x_in_bytes: usize,
    pub dst_y: usize,
    pub dst_z: usize,
    pub dst_lod: usize,
    pub dst_memory_type: c_uint,
    pub dst_host: *mut c_void,
    pub dst_device: CUdeviceptr,
    pub dst_array: CUarray,
    pub reserved1: *mut c_void,
    pub dst_pitch: usize,
    pub dst_height: usize,
    pub width_in_bytes: usize,
    pub height: usize,
    pub depth: usize,
}

/// `CUDA_MEMCPY3D_PEER`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Memcpy3DPeer {
    pub src_x_in_bytes: usize,
    pub src_y: usize,
    pub src_z: usize,
    pub src_lod: usize,
    pub src_memory_type: c_uint,
    pub src_host: *const c_void,
    pub src_device: CUdeviceptr,
    pub src_array: CUarray,
    pub src_context: CUcontext,
    pub src_pitch: usize,
    pub src_height: usize,
    pub dst_x_in_bytes: usize,
    pub dst_y: usize,
    pub dst_z: usize,
    pub dst_lod: usize,
    pub dst_memory_type: c_uint,
    pub dst_host: *mut c_void,
    pub dst_device: CUdeviceptr,
    pub dst_array: CUarray,
    pub dst_context: CUcontext,
    pub dst_pitch: usize,
    pub dst_height: usize,
    pub width_in_bytes: usize,
    pub height: usize,
    pub depth: usize,
}

/// `CUmemLocation`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MemLocation {
    pub kind: c_int,
    pub id: c_int,
}

/// `CUmemAllocationProp`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MemAllocationProp {
    pub kind: c_int,
    pub requested_handle_types: c_int,
    pub location: MemLocation,
    pub win32_handle_meta_data: *mut c_void,
    pub compression_type: u8,
    pub gpu_direct_rdma_capable: u8,
    pub usage: u16,
    pub reserved: [u8; 4],
}

/// `CUmemAccessDesc`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MemAccessDesc {
    pub location: MemLocation,
    pub flags: c_int,
}

/// `CUmemPoolProps`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MemPoolProps {
    pub alloc_type: c_int,
    pub handle_types: c_int,
    pub location: MemLocation,
    pub win32_security_attributes: *mut c_void,
    pub max_size: usize,
    pub usage: u16,
    pub reserved: [u8; 54],
}

/// `CUDA_MEM_ALLOC_NODE_PARAMS`.
#[repr(C)]
pub struct MemAllocNodeParams {
    pub pool: MemPoolProps,
    pub access: *const MemAccessDesc,
    pub access_count: usize,
    pub bytes: usize,
    pub address: CUdeviceptr,
}

/// `CUDA_KERNEL_NODE_PARAMS` (version 1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct KernelNodeParams {
    pub func: CUfunction,
    pub grid_dim_x: c_uint,
    pub grid_dim_y: c_uint,
    pub grid_dim_z: c_uint,
    pub block_dim_x: c_uint,
    pub block_dim_y: c_uint,
    pub block_dim_z: c_uint,
    pub shared_mem_bytes: c_uint,
    pub kernel_params: *mut *mut c_void,
    pub extra: *mut *mut c_void,
}

/// `CUDA_MEMSET_NODE_PARAMS`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MemsetNodeParams {
    pub dst: CUdeviceptr,
    pub pitch: usize,
    pub value: c_uint,
    pub element_size: c_uint,
    pub width: usize,
    pub height: usize,
}

/// `CUDA_GRAPH_INSTANTIATE_PARAMS`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct InstantiateParams {
    pub flags: u64,
    pub upload_stream: CUstream,
    pub err_node_out: CUgraphNode,
    pub result_out: c_int,
}

/// `CUgraphExecUpdateResultInfo`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ExecUpdateResultInfo {
    pub result: c_int,
    pub error_node: CUgraphNode,
    pub error_from_node: CUgraphNode,
}

/// `CUipcMemHandle` and `CUipcEventHandle`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct IpcHandle {
    pub reserved: [u8; 64],
}

/// `CUjitInputType` of PTX text.
pub const JIT_INPUT_PTX: c_int = 1;
/// A cubin, relocatable ones among them (`CU_JIT_INPUT_CUBIN`).
pub const JIT_INPUT_CUBIN: c_int = 0;

pub const CUDA_SUCCESS: CUresult = 0;

/// `CUdevice_attribute` values zlocm reads.
pub mod attr {
    use std::ffi::c_int;
    pub const MAX_THREADS_PER_BLOCK: c_int = 1;
    pub const MAX_BLOCK_DIM_X: c_int = 2;
    pub const MAX_BLOCK_DIM_Y: c_int = 3;
    pub const MAX_BLOCK_DIM_Z: c_int = 4;
    pub const MAX_GRID_DIM_X: c_int = 5;
    pub const MAX_GRID_DIM_Y: c_int = 6;
    pub const MAX_GRID_DIM_Z: c_int = 7;
    pub const WARP_SIZE: c_int = 10;
    pub const MAX_REGISTERS_PER_BLOCK: c_int = 12;
    pub const CLOCK_RATE: c_int = 13;
    pub const MAX_THREADS_PER_MULTIPROCESSOR: c_int = 39;
    pub const MAX_SHARED_MEMORY_PER_MULTIPROCESSOR: c_int = 81;
    pub const MAX_REGISTERS_PER_MULTIPROCESSOR: c_int = 82;
    pub const MAX_BLOCKS_PER_MULTIPROCESSOR: c_int = 106;
    pub const RESERVED_SHARED_MEMORY_PER_BLOCK: c_int = 111;
    pub const TOTAL_CONSTANT_MEMORY: c_int = 9;
    pub const CONCURRENT_KERNELS: c_int = 31;
    pub const ECC_ENABLED: c_int = 32;
    pub const PCI_BUS_ID: c_int = 33;
    pub const PCI_DEVICE_ID: c_int = 34;
    pub const MEMORY_CLOCK_RATE: c_int = 36;
    pub const GLOBAL_MEMORY_BUS_WIDTH: c_int = 37;
    pub const L2_CACHE_SIZE: c_int = 38;
    pub const ASYNC_ENGINE_COUNT: c_int = 40;
    pub const PCI_DOMAIN_ID: c_int = 50;
    pub const MANAGED_MEMORY: c_int = 83;
    pub const COMPUTE_CAPABILITY_MAJOR: c_int = 75;
    pub const COMPUTE_CAPABILITY_MINOR: c_int = 76;
    pub const MULTIPROCESSOR_COUNT: c_int = 16;
    pub const MAX_SHARED_MEMORY_PER_BLOCK_OPTIN: c_int = 97;
    pub const KERNEL_EXEC_TIMEOUT: c_int = 17;
    pub const INTEGRATED: c_int = 18;
    pub const HOST_NATIVE_ATOMIC_SUPPORTED: c_int = 86;
    pub const PAGEABLE_MEMORY_ACCESS: c_int = 88;
    pub const CONCURRENT_MANAGED_ACCESS: c_int = 89;
    pub const CAN_USE_HOST_POINTER_FOR_REGISTERED_MEM: c_int = 91;
    pub const COOPERATIVE_LAUNCH: c_int = 95;
    pub const PAGEABLE_MEMORY_ACCESS_USES_HOST_PAGE_TABLES: c_int = 100;
    pub const DIRECT_MANAGED_MEM_ACCESS_FROM_HOST: c_int = 101;
    pub const VIRTUAL_MEMORY_MANAGEMENT_SUPPORTED: c_int = 102;
    pub const MEMPOOL_SUPPORTED_HANDLE_TYPES: c_int = 119;
    pub const DMA_BUF_SUPPORTED: c_int = 124;
    pub const HOST_NUMA_ID: c_int = 134;
}

/// `CUjit_option` values zlocm passes.
pub mod jit {
    use std::ffi::c_int;
    pub const ERROR_LOG_BUFFER: c_int = 5;
    pub const ERROR_LOG_BUFFER_SIZE_BYTES: c_int = 6;
}

/// `CUfunction_attribute` values zlocm reads and sets.
pub const FUNC_ATTRIBUTE_MAX_THREADS_PER_BLOCK: c_int = 0;
pub const FUNC_ATTRIBUTE_SHARED_SIZE_BYTES: c_int = 1;
pub const FUNC_ATTRIBUTE_MAX_DYNAMIC_SHARED_SIZE_BYTES: c_int = 8;

/// `CUpointer_attribute` values zlocm reads.
pub mod pointer_attr {
    use std::ffi::c_int;
    pub const CONTEXT: c_int = 1;
    pub const MEMORY_TYPE: c_int = 2;
    pub const DEVICE_POINTER: c_int = 3;
    pub const HOST_POINTER: c_int = 4;
    pub const IS_MANAGED: c_int = 8;
    pub const DEVICE_ORDINAL: c_int = 9;
}

macro_rules! driver {
    ($($name:ident($($t:ty),* $(,)?);)* @optional $($opt:ident($($ot:ty),* $(,)?);)*) => {
        /// The resolved driver entry points.
        pub struct Driver {
            $(pub $name: unsafe extern "C" fn($($t),*) -> CUresult,)*
            $(pub $opt: Option<unsafe extern "C" fn($($ot),*) -> CUresult>,)*
            _lib: libloading::Library,
        }

        impl Driver {
            fn load() -> Result<Self, String> {
                // SAFETY: loading the system CUDA driver runs its initializers, which is what using it means.
                let lib = unsafe { libloading::Library::new("libcuda.so.1") }.map_err(|e| e.to_string())?;
                Ok(Self {
                    $($name: *unsafe { lib.get(concat!(stringify!($name), "\0").as_bytes()) }
                        .map_err(|e| format!("{}: {e}", stringify!($name)))?,)*
                    $($opt: unsafe { lib.get(concat!(stringify!($opt), "\0").as_bytes()) }.ok().map(|f| *f),)*
                    _lib: lib,
                })
            }
        }
    };
}

driver! {
    cuInit(c_uint);
    cuDeviceGetCount(*mut c_int);
    cuDeviceGetName(*mut c_char, c_int, CUdevice);
    cuDeviceGetAttribute(*mut c_int, c_int, CUdevice);
    cuDeviceTotalMem_v2(*mut usize, CUdevice);
    cuDeviceGetPCIBusId(*mut c_char, c_int, CUdevice);
    cuDeviceGetUuid_v2(*mut [c_char; 16], CUdevice);
    cuDeviceCanAccessPeer(*mut c_int, CUdevice, CUdevice);
    cuDevicePrimaryCtxRetain(*mut CUcontext, CUdevice);
    cuDevicePrimaryCtxGetState(CUdevice, *mut c_uint, *mut c_int);
    cuDevicePrimaryCtxSetFlags_v2(CUdevice, c_uint);
    cuCtxSetCurrent(CUcontext);
    cuCtxGetCurrent(*mut CUcontext);
    cuCtxGetDevice(*mut CUdevice);
    cuCtxPushCurrent_v2(CUcontext);
    cuCtxPopCurrent_v2(*mut CUcontext);
    cuCtxCreate_v2(*mut CUcontext, c_uint, CUdevice);
    cuCtxDestroy_v2(CUcontext);
    cuCtxSynchronize();
    cuCtxGetStreamPriorityRange(*mut c_int, *mut c_int);
    cuMemAlloc_v2(*mut CUdeviceptr, usize);
    cuMemFree_v2(CUdeviceptr);
    cuMemAllocAsync(*mut CUdeviceptr, usize, CUstream);
    cuMemFreeAsync(CUdeviceptr, CUstream);
    cuMemGetInfo_v2(*mut usize, *mut usize);
    cuMemHostAlloc(*mut *mut c_void, usize, c_uint);
    cuMemFreeHost(*mut c_void);
    cuMemHostRegister_v2(*mut c_void, usize, c_uint);
    cuMemHostUnregister(*mut c_void);
    cuMemHostGetDevicePointer_v2(*mut CUdeviceptr, *mut c_void, c_uint);
    cuPointerGetAttribute(*mut c_void, c_int, CUdeviceptr);
    cuMemcpy(CUdeviceptr, CUdeviceptr, usize);
    cuMemcpyAsync(CUdeviceptr, CUdeviceptr, usize, CUstream);
    cuMemcpyDtoHAsync_v2(*mut c_void, CUdeviceptr, usize, CUstream);
    cuMemcpyHtoDAsync_v2(CUdeviceptr, *const c_void, usize, CUstream);
    cuMemsetD8_v2(CUdeviceptr, u8, usize);
    cuMemsetD8Async(CUdeviceptr, u8, usize, CUstream);
    cuMemsetD32_v2(CUdeviceptr, c_uint, usize);
    cuMemsetD32Async(CUdeviceptr, c_uint, usize, CUstream);
    cuStreamCreate(*mut CUstream, c_uint);
    cuStreamCreateWithPriority(*mut CUstream, c_uint, c_int);
    cuStreamDestroy_v2(CUstream);
    cuStreamSynchronize(CUstream);
    cuStreamQuery(CUstream);
    cuStreamWaitEvent(CUstream, CUevent, c_uint);
    cuStreamGetPriority(CUstream, *mut c_int);
    cuStreamGetFlags(CUstream, *mut c_uint);
    cuStreamGetCtx(CUstream, *mut CUcontext);
    cuStreamIsCapturing(CUstream, *mut c_uint);
    cuStreamGetCaptureInfo_v3(CUstream, *mut c_uint, *mut u64, *mut *mut c_void, *mut *const *mut c_void, *mut *const c_void, *mut usize);
    cuThreadExchangeStreamCaptureMode(*mut c_uint);
    cuEventCreate(*mut CUevent, c_uint);
    cuEventRecord(CUevent, CUstream);
    cuEventSynchronize(CUevent);
    cuEventQuery(CUevent);
    cuEventElapsedTime(*mut f32, CUevent, CUevent);
    cuEventDestroy_v2(CUevent);
    cuModuleLoadDataEx(*mut CUmodule, *const c_void, c_uint, *mut c_int, *mut *mut c_void);
    cuModuleGetFunction(*mut CUfunction, CUmodule, *const c_char);
    cuModuleGetGlobal_v2(*mut CUdeviceptr, *mut usize, CUmodule, *const c_char);
    cuModuleUnload(CUmodule);
    cuLinkCreate_v2(c_uint, *mut c_int, *mut *mut c_void, *mut CUlinkState);
    cuLinkAddData_v2(CUlinkState, c_int, *mut c_void, usize, *const c_char, c_uint, *mut c_int, *mut *mut c_void);
    cuLinkComplete(CUlinkState, *mut *mut c_void, *mut usize);
    cuLinkDestroy(CUlinkState);
    cuDriverGetVersion(*mut c_int);
    cuFuncSetAttribute(CUfunction, c_int, c_int);
    cuFuncGetAttribute(*mut c_int, c_int, CUfunction);
    cuOccupancyMaxActiveBlocksPerMultiprocessor(*mut c_int, CUfunction, c_int, usize);
    cuArray3DGetDescriptor_v2(*mut c_void, CUarray);
    cuArrayCreate_v2(*mut CUarray, *const c_void);
    cuArray3DCreate_v2(*mut CUarray, *const c_void);
    cuArrayDestroy(CUarray);
    cuArrayGetDescriptor_v2(*mut c_void, CUarray);
    cuMipmappedArrayCreate(*mut *mut c_void, *const c_void, c_uint);
    cuMipmappedArrayDestroy(*mut c_void);
    cuMipmappedArrayGetLevel(*mut CUarray, *mut c_void, c_uint);
    cuMemcpyAtoA_v2(CUarray, usize, CUarray, usize, usize);
    cuDeviceGetTexture1DLinearMaxWidth(*mut usize, c_int, c_uint, CUdevice);
    cuMemcpyAtoD_v2(CUdeviceptr, CUarray, usize, usize);
    cuMemcpyAtoH_v2(*mut c_void, CUarray, usize, usize);
    cuMemcpyAtoHAsync_v2(*mut c_void, CUarray, usize, usize, CUstream);
    cuMemcpyDtoA_v2(CUarray, usize, CUdeviceptr, usize);
    cuMemcpyHtoA_v2(CUarray, usize, *const c_void, usize);
    cuMemcpyHtoAAsync_v2(CUarray, usize, *const c_void, usize, CUstream);
    cuMemcpy2D_v2(*const Memcpy2D);
    cuMemcpy2DAsync_v2(*const Memcpy2D, CUstream);
    cuMemcpy2DUnaligned_v2(*const Memcpy2D);
    cuMemcpy3D_v2(*const Memcpy3D);
    cuMemcpy3DAsync_v2(*const Memcpy3D, CUstream);
    cuMemcpy3DPeer(*const Memcpy3DPeer);
    cuMemcpy3DPeerAsync(*const Memcpy3DPeer, CUstream);
    cuMemcpyPeer(CUdeviceptr, CUcontext, CUdeviceptr, CUcontext, usize);
    cuMemcpyPeerAsync(CUdeviceptr, CUcontext, CUdeviceptr, CUcontext, usize, CUstream);
    cuMemsetD16_v2(CUdeviceptr, u16, usize);
    cuMemsetD16Async(CUdeviceptr, u16, usize, CUstream);
    cuMemsetD2D8_v2(CUdeviceptr, usize, u8, usize, usize);
    cuMemsetD2D8Async(CUdeviceptr, usize, u8, usize, usize, CUstream);
    cuMemsetD2D16_v2(CUdeviceptr, usize, u16, usize, usize);
    cuMemsetD2D16Async(CUdeviceptr, usize, u16, usize, usize, CUstream);
    cuMemsetD2D32_v2(CUdeviceptr, usize, c_uint, usize, usize);
    cuMemsetD2D32Async(CUdeviceptr, usize, c_uint, usize, usize, CUstream);
    cuMemAllocPitch_v2(*mut CUdeviceptr, *mut usize, usize, usize, c_uint);
    cuMemAllocManaged(*mut CUdeviceptr, usize, c_uint);
    cuMemHostGetFlags(*mut c_uint, *mut c_void);
    cuMemAdvise_v2(CUdeviceptr, usize, c_int, MemLocation);
    cuMemPrefetchAsync_v2(CUdeviceptr, usize, MemLocation, c_uint, CUstream);
    cuMemRangeGetAttribute(*mut c_void, usize, c_int, CUdeviceptr, usize);
    cuMemGetAddressRange_v2(*mut CUdeviceptr, *mut usize, CUdeviceptr);
    cuPointerSetAttribute(*const c_void, c_int, CUdeviceptr);
    cuPointerGetAttributes(c_uint, *mut c_int, *mut *mut c_void, CUdeviceptr);
    cuStreamAttachMemAsync(CUstream, CUdeviceptr, usize, c_uint);
    cuMemCreate(*mut u64, usize, *const MemAllocationProp, u64);
    cuMemRelease(u64);
    cuMemAddressReserve(*mut CUdeviceptr, usize, usize, CUdeviceptr, u64);
    cuMemAddressFree(CUdeviceptr, usize);
    cuMemMap(CUdeviceptr, usize, usize, u64, u64);
    cuMemUnmap(CUdeviceptr, usize);
    cuMemSetAccess(CUdeviceptr, usize, *const MemAccessDesc, usize);
    cuMemGetAccess(*mut u64, *const MemLocation, CUdeviceptr);
    cuMemGetAllocationGranularity(*mut usize, *const MemAllocationProp, c_int);
    cuMemGetAllocationPropertiesFromHandle(*mut MemAllocationProp, u64);
    cuMemExportToShareableHandle(*mut c_void, u64, c_int, u64);
    cuMemImportFromShareableHandle(*mut u64, *mut c_void, c_int);
    cuMemRetainAllocationHandle(*mut u64, *mut c_void);
    cuMemGetHandleForAddressRange(*mut c_void, CUdeviceptr, usize, c_int, u64);
    cuMemMapArrayAsync(*mut c_void, c_uint, CUstream);
    cuMemPoolCreate(*mut CUmemoryPool, *const MemPoolProps);
    cuMemPoolDestroy(CUmemoryPool);
    cuMemPoolSetAttribute(CUmemoryPool, c_int, *mut c_void);
    cuMemPoolGetAttribute(CUmemoryPool, c_int, *mut c_void);
    cuMemPoolSetAccess(CUmemoryPool, *const MemAccessDesc, usize);
    cuMemPoolGetAccess(*mut c_int, CUmemoryPool, *mut MemLocation);
    cuMemPoolTrimTo(CUmemoryPool, usize);
    cuMemPoolExportToShareableHandle(*mut c_void, CUmemoryPool, c_int, u64);
    cuMemPoolImportFromShareableHandle(*mut CUmemoryPool, *mut c_void, c_int, u64);
    cuMemPoolExportPointer(*mut [u8; 64], CUdeviceptr);
    cuMemPoolImportPointer(*mut CUdeviceptr, CUmemoryPool, *mut [u8; 64]);
    cuMemAllocFromPoolAsync(*mut CUdeviceptr, usize, CUmemoryPool, CUstream);
    cuDeviceGetDefaultMemPool(*mut CUmemoryPool, CUdevice);
    cuDeviceGetMemPool(*mut CUmemoryPool, CUdevice);
    cuDeviceSetMemPool(CUdevice, CUmemoryPool);
    cuIpcGetMemHandle(*mut IpcHandle, CUdeviceptr);
    cuIpcOpenMemHandle_v2(*mut CUdeviceptr, IpcHandle, c_uint);
    cuIpcCloseMemHandle(CUdeviceptr);
    cuIpcGetEventHandle(*mut IpcHandle, CUevent);
    cuIpcOpenEventHandle(*mut CUevent, IpcHandle);
    cuLaunchHostFunc(CUstream, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
    cuStreamAddCallback(CUstream, Option<unsafe extern "C" fn(CUstream, CUresult, *mut c_void)>, *mut c_void, c_uint);
    cuStreamWaitValue32_v2(CUstream, CUdeviceptr, u32, c_uint);
    cuStreamWaitValue64_v2(CUstream, CUdeviceptr, u64, c_uint);
    cuStreamWriteValue32_v2(CUstream, CUdeviceptr, u32, c_uint);
    cuStreamWriteValue64_v2(CUstream, CUdeviceptr, u64, c_uint);
    cuStreamBatchMemOp_v2(CUstream, c_uint, *mut c_void, c_uint);
    cuStreamBeginCapture_v2(CUstream, c_uint);
    cuStreamBeginCaptureToGraph(CUstream, CUgraph, *const CUgraphNode, *const c_void, usize, c_uint);
    cuStreamEndCapture(CUstream, *mut CUgraph);
    cuStreamGetCaptureInfo_v2(CUstream, *mut c_uint, *mut u64, *mut CUgraph, *mut *const CUgraphNode, *mut usize);
    cuStreamUpdateCaptureDependencies(CUstream, *mut CUgraphNode, usize, c_uint);
    cuStreamGetAttribute(CUstream, c_int, *mut c_void);
    cuStreamSetAttribute(CUstream, c_int, *const c_void);
    cuStreamCopyAttributes(CUstream, CUstream);
    cuStreamGetId(CUstream, *mut u64);
    cuCtxEnablePeerAccess(CUcontext, c_uint);
    cuCtxDisablePeerAccess(CUcontext);
    cuDeviceGetP2PAttribute(*mut c_int, c_int, CUdevice, CUdevice);
    cuDeviceGetByPCIBusId(*mut CUdevice, *const c_char);
    cuCtxSetLimit(c_int, usize);
    cuCtxGetLimit(*mut usize, c_int);
    cuCtxSetCacheConfig(c_int);
    cuCtxGetCacheConfig(*mut c_int);
    cuCtxGetFlags(*mut c_uint);
    cuEventRecordWithFlags(CUevent, CUstream, c_uint);
    cuLaunchCooperativeKernel(CUfunction, c_uint, c_uint, c_uint, c_uint, c_uint, c_uint, c_uint, CUstream, *mut *mut c_void);
    cuProfilerStart();
    cuProfilerStop();
    cuOccupancyAvailableDynamicSMemPerBlock(*mut usize, CUfunction, c_int, c_int);
    cuUserObjectCreate(*mut CUuserObject, *mut c_void, Option<unsafe extern "C" fn(*mut c_void)>, c_uint, c_uint);
    cuUserObjectRetain(CUuserObject, c_uint);
    cuUserObjectRelease(CUuserObject, c_uint);
    cuGraphRetainUserObject(CUgraph, CUuserObject, c_uint, c_uint);
    cuGraphReleaseUserObject(CUgraph, CUuserObject, c_uint);
    cuDeviceGetGraphMemAttribute(CUdevice, c_int, *mut c_void);
    cuDeviceSetGraphMemAttribute(CUdevice, c_int, *mut c_void);
    cuDeviceGraphMemTrim(CUdevice);
    cuImportExternalMemory(*mut *mut c_void, *const c_void);
    cuDestroyExternalMemory(*mut c_void);
    cuExternalMemoryGetMappedBuffer(*mut CUdeviceptr, *mut c_void, *const c_void);
    cuImportExternalSemaphore(*mut *mut c_void, *const c_void);
    cuDestroyExternalSemaphore(*mut c_void);
    cuSignalExternalSemaphoresAsync(*const *mut c_void, *const c_void, c_uint, CUstream);
    cuWaitExternalSemaphoresAsync(*const *mut c_void, *const c_void, c_uint, CUstream);
    cuGLGetDevices_v2(*mut c_uint, *mut CUdevice, c_uint, c_int);
    cuGraphicsGLRegisterBuffer(*mut *mut c_void, c_uint, c_uint);
    cuGraphicsGLRegisterImage(*mut *mut c_void, c_uint, c_uint, c_uint);
    cuGraphicsMapResources(c_uint, *mut *mut c_void, CUstream);
    cuGraphicsUnmapResources(c_uint, *mut *mut c_void, CUstream);
    cuGraphicsResourceGetMappedPointer_v2(*mut CUdeviceptr, *mut usize, *mut c_void);
    cuGraphicsSubResourceGetMappedArray(*mut *mut c_void, *mut c_void, c_uint, c_uint);
    cuGraphicsUnregisterResource(*mut c_void);
    cuGraphCreate(*mut CUgraph, c_uint);
    cuGraphDestroy(CUgraph);
    cuGraphClone(*mut CUgraph, CUgraph);
    cuGraphAddKernelNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const KernelNodeParams);
    cuGraphKernelNodeGetParams(CUgraphNode, *mut KernelNodeParams);
    cuGraphKernelNodeSetParams(CUgraphNode, *const KernelNodeParams);
    cuGraphExecKernelNodeSetParams(CUgraphExec, CUgraphNode, *const KernelNodeParams);
    cuGraphAddMemcpyNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const Memcpy3D, CUcontext);
    cuGraphMemcpyNodeGetParams(CUgraphNode, *mut Memcpy3D);
    cuGraphMemcpyNodeSetParams(CUgraphNode, *const Memcpy3D);
    cuGraphExecMemcpyNodeSetParams(CUgraphExec, CUgraphNode, *const Memcpy3D, CUcontext);
    cuGraphAddMemsetNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const MemsetNodeParams, CUcontext);
    cuGraphMemsetNodeGetParams(CUgraphNode, *mut MemsetNodeParams);
    cuGraphMemsetNodeSetParams(CUgraphNode, *const MemsetNodeParams);
    cuGraphExecMemsetNodeSetParams(CUgraphExec, CUgraphNode, *const MemsetNodeParams, CUcontext);
    cuGraphAddHostNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const c_void);
    cuGraphHostNodeGetParams(CUgraphNode, *mut c_void);
    cuGraphHostNodeSetParams(CUgraphNode, *const c_void);
    cuGraphExecHostNodeSetParams(CUgraphExec, CUgraphNode, *const c_void);
    cuGraphAddChildGraphNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, CUgraph);
    cuGraphChildGraphNodeGetGraph(CUgraphNode, *mut CUgraph);
    cuGraphNodeSetParams(CUgraphNode, *mut c_void);
    cuGraphExecChildGraphNodeSetParams(CUgraphExec, CUgraphNode, CUgraph);
    cuGraphAddEmptyNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize);
    cuGraphAddEventRecordNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, CUevent);
    cuGraphEventRecordNodeGetEvent(CUgraphNode, *mut CUevent);
    cuGraphEventRecordNodeSetEvent(CUgraphNode, CUevent);
    cuGraphExecEventRecordNodeSetEvent(CUgraphExec, CUgraphNode, CUevent);
    cuGraphAddEventWaitNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, CUevent);
    cuGraphEventWaitNodeGetEvent(CUgraphNode, *mut CUevent);
    cuGraphEventWaitNodeSetEvent(CUgraphNode, CUevent);
    cuGraphExecEventWaitNodeSetEvent(CUgraphExec, CUgraphNode, CUevent);
    cuGraphAddMemAllocNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *mut c_void);
    cuGraphMemAllocNodeGetParams(CUgraphNode, *mut MemAllocNodeParams);
    cuGraphAddMemFreeNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, CUdeviceptr);
    cuGraphMemFreeNodeGetParams(CUgraphNode, *mut CUdeviceptr);
    cuGraphAddBatchMemOpNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const c_void);
    cuGraphBatchMemOpNodeGetParams(CUgraphNode, *mut c_void);
    cuGraphBatchMemOpNodeSetParams(CUgraphNode, *const c_void);
    cuGraphExecBatchMemOpNodeSetParams(CUgraphExec, CUgraphNode, *const c_void);
    cuGraphAddExternalSemaphoresSignalNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const c_void);
    cuGraphExternalSemaphoresSignalNodeGetParams(CUgraphNode, *mut c_void);
    cuGraphExternalSemaphoresSignalNodeSetParams(CUgraphNode, *const c_void);
    cuGraphExecExternalSemaphoresSignalNodeSetParams(CUgraphExec, CUgraphNode, *const c_void);
    cuGraphAddExternalSemaphoresWaitNode(*mut CUgraphNode, CUgraph, *const CUgraphNode, usize, *const c_void);
    cuGraphExternalSemaphoresWaitNodeGetParams(CUgraphNode, *mut c_void);
    cuGraphExternalSemaphoresWaitNodeSetParams(CUgraphNode, *const c_void);
    cuGraphExecExternalSemaphoresWaitNodeSetParams(CUgraphExec, CUgraphNode, *const c_void);
    cuGraphGetNodes(CUgraph, *mut CUgraphNode, *mut usize);
    cuGraphGetRootNodes(CUgraph, *mut CUgraphNode, *mut usize);
    cuGraphGetEdges(CUgraph, *mut CUgraphNode, *mut CUgraphNode, *mut usize);
    cuGraphNodeGetDependencies(CUgraphNode, *mut CUgraphNode, *mut usize);
    cuGraphNodeGetDependentNodes(CUgraphNode, *mut CUgraphNode, *mut usize);
    cuGraphAddDependencies(CUgraph, *const CUgraphNode, *const CUgraphNode, usize);
    cuGraphRemoveDependencies(CUgraph, *const CUgraphNode, *const CUgraphNode, usize);
    cuGraphDestroyNode(CUgraphNode);
    cuGraphNodeFindInClone(*mut CUgraphNode, CUgraphNode, CUgraph);
    cuGraphNodeGetType(CUgraphNode, *mut c_int);
    cuGraphNodeSetEnabled(CUgraphExec, CUgraphNode, c_uint);
    cuGraphNodeGetEnabled(CUgraphExec, CUgraphNode, *mut c_uint);
    cuGraphInstantiateWithFlags(*mut CUgraphExec, CUgraph, u64);
    cuGraphInstantiateWithParams(*mut CUgraphExec, CUgraph, *mut InstantiateParams);
    cuGraphExecGetFlags(CUgraphExec, *mut u64);
    cuGraphExecUpdate_v2(CUgraphExec, CUgraph, *mut ExecUpdateResultInfo);
    cuGraphExecDestroy(CUgraphExec);
    cuGraphLaunch(CUgraphExec, CUstream);
    cuGraphUpload(CUgraphExec, CUstream);
    cuGraphDebugDotPrint(CUgraph, *const c_char, c_uint);
    cuGraphKernelNodeGetAttribute(CUgraphNode, c_int, *mut c_void);
    cuGraphKernelNodeSetAttribute(CUgraphNode, c_int, *const c_void);
    cuGraphKernelNodeCopyAttributes(CUgraphNode, CUgraphNode);
    cuLaunchKernel(CUfunction, c_uint, c_uint, c_uint, c_uint, c_uint, c_uint, c_uint, CUstream, *mut *mut c_void, *mut *mut c_void);
    @optional
    cuMemDiscardBatchAsync(*mut CUdeviceptr, *mut usize, usize, u64, CUstream);
    cuMemPrefetchBatchAsync(*mut CUdeviceptr, *mut usize, usize, *mut MemLocation, *mut usize, usize, u64, CUstream);
    cuMemDiscardAndPrefetchBatchAsync(*mut CUdeviceptr, *mut usize, usize, *mut MemLocation, *mut usize, usize, u64, CUstream);
    cuMemGetMemPool(*mut CUmemoryPool, *mut MemLocation, c_int);
    cuMemSetMemPool(*mut MemLocation, c_int, CUmemoryPool);
    cuExternalMemoryGetMappedMipmappedArray(*mut *mut c_void, *mut c_void, *const c_void);
    cuMipmappedArrayGetMemoryRequirements(*mut c_void, *mut c_void, CUdevice);
    cuDevSmResourceSplit(*mut DevResource, c_uint, *const DevResource, *mut DevResource, c_uint, *mut c_void);
    cuStreamGetDevResource(CUstream, *mut DevResource, c_int);
    cuCtxGetDevResource(CUcontext, *mut DevResource, c_int);
    cuCtxGetId(CUcontext, *mut u64);
    cuCtxRecordEvent(CUcontext, CUevent);
    cuCtxWaitEvent(CUcontext, CUevent);
    cuGreenCtxDestroy(CUgreenCtx);
    cuGreenCtxGetDevResource(CUgreenCtx, *mut DevResource, c_int);
    cuGreenCtxGetId(CUgreenCtx, *mut u64);
    cuGreenCtxRecordEvent(CUgreenCtx, CUevent);
    cuGreenCtxWaitEvent(CUgreenCtx, CUevent);
}

/// The driver, loaded once; `Err` says why it could not be (no NVIDIA driver in this process's environment).
pub fn driver() -> Result<&'static Driver, &'static str> {
    static DRIVER: OnceLock<Result<Driver, String>> = OnceLock::new();
    DRIVER.get_or_init(Driver::load).as_ref().map_err(String::as_str)
}

/// Queries a node's containing graph when the installed driver exposes the query.
///
/// # Safety
/// `node` must satisfy the CUDA API's handle requirements.
pub unsafe fn containing_graph(d: &Driver, node: CUgraphNode) -> Option<Result<CUgraph, CUresult>> {
    type Query = unsafe extern "C" fn(CUgraphNode, *mut CUgraph) -> CUresult;
    static QUERY: OnceLock<Option<Query>> = OnceLock::new();
    // SAFETY: this symbol, if present, has the `Query` signature in CUDA. The driver stays loaded.
    let f =
        (*QUERY.get_or_init(|| unsafe { d._lib.get::<Query>(b"cuGraphNodeGetContainingGraph\0").ok().map(|f| *f) }))?;
    let mut graph = std::ptr::null_mut();
    // SAFETY: `node` is supplied by the caller and `graph` is writable.
    let r = unsafe { f(node, &mut graph) };
    Some(if r == CUDA_SUCCESS { Ok(graph) } else { Err(r) })
}

/// `CUgreenCtx`.
pub type CUgreenCtx = *mut c_void;
/// `CUdevResourceDesc`.
pub type CUdevResourceDesc = *mut c_void;

/// `CU_DEV_RESOURCE_TYPE_SM`.
pub const DEV_RESOURCE_TYPE_SM: c_int = 1;
/// `CU_GREEN_CTX_DEFAULT_STREAM`, which `cuGreenCtxCreate` requires.
pub const GREEN_CTX_DEFAULT_STREAM: c_uint = 1;
/// `CU_STREAM_NON_BLOCKING`, which `cuGreenCtxStreamCreate` requires.
pub const STREAM_NON_BLOCKING: c_uint = 1;

/// `CUdevSmResource`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DevSmResource {
    pub sm_count: c_uint,
    pub min_sm_partition_size: c_uint,
    pub sm_coscheduled_alignment: c_uint,
    pub flags: c_uint,
}

/// `CUdevResource` (`RESOURCE_ABI_VERSION` 1, 144 bytes): its type, internal padding, the union whose SM member
/// is `sm` (40 bytes) and the next-resource pointer.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DevResource {
    pub kind: c_int,
    _internal: [u8; 92],
    pub sm: DevSmResource,
    _union_rest: [u8; 24],
    _next: *mut c_void,
}

impl Default for DevResource {
    fn default() -> Self {
        Self {
            kind: 0,
            _internal: [0; 92],
            sm: DevSmResource::default(),
            _union_rest: [0; 24],
            _next: std::ptr::null_mut(),
        }
    }
}

/// `CUgraphEdgeData`: the ports an edge joins and its type (`CU_GRAPH_DEPENDENCY_TYPE_*`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GraphEdgeData {
    pub from_port: u8,
    pub to_port: u8,
    pub kind: u8,
    pub reserved: [u8; 5],
}

/// The green-context entry points (CUDA 12.4 and later), resolved apart from `Driver` so that an older driver
/// still loads; with them the graph edge functions that carry edge data (12.3 and later).
pub struct Green {
    pub cuDeviceGetDevResource: unsafe extern "C" fn(CUdevice, *mut DevResource, c_int) -> CUresult,
    pub cuDevSmResourceSplitByCount: unsafe extern "C" fn(
        *mut DevResource,
        *mut c_uint,
        *const DevResource,
        *mut DevResource,
        c_uint,
        c_uint,
    ) -> CUresult,
    pub cuDevResourceGenerateDesc: unsafe extern "C" fn(*mut CUdevResourceDesc, *mut DevResource, c_uint) -> CUresult,
    pub cuGreenCtxCreate: unsafe extern "C" fn(*mut CUgreenCtx, CUdevResourceDesc, CUdevice, c_uint) -> CUresult,
    pub cuGreenCtxStreamCreate: unsafe extern "C" fn(*mut CUstream, CUgreenCtx, c_uint, c_int) -> CUresult,
    pub cuCtxFromGreenCtx: unsafe extern "C" fn(*mut CUcontext, CUgreenCtx) -> CUresult,
    pub cuGraphGetEdges_v2:
        unsafe extern "C" fn(CUgraph, *mut CUgraphNode, *mut CUgraphNode, *mut GraphEdgeData, *mut usize) -> CUresult,
    pub cuGraphNodeGetDependencies_v2:
        unsafe extern "C" fn(CUgraphNode, *mut CUgraphNode, *mut GraphEdgeData, *mut usize) -> CUresult,
    pub cuGraphNodeGetDependentNodes_v2:
        unsafe extern "C" fn(CUgraphNode, *mut CUgraphNode, *mut GraphEdgeData, *mut usize) -> CUresult,
    pub cuGraphAddDependencies_v2:
        unsafe extern "C" fn(CUgraph, *const CUgraphNode, *const CUgraphNode, *const GraphEdgeData, usize) -> CUresult,
    _lib: libloading::Library,
}

/// The green-context entry points, if the driver has them.
pub fn green() -> Option<&'static Green> {
    static GREEN: OnceLock<Option<Green>> = OnceLock::new();
    GREEN
        .get_or_init(|| {
            // SAFETY: the system CUDA driver, already loaded by `driver`; the symbols have the types above (cuda.h).
            unsafe {
                let lib = libloading::Library::new("libcuda.so.1").ok()?;
                Some(Green {
                    cuDeviceGetDevResource: *lib.get(b"cuDeviceGetDevResource\0").ok()?,
                    cuDevSmResourceSplitByCount: *lib.get(b"cuDevSmResourceSplitByCount\0").ok()?,
                    cuDevResourceGenerateDesc: *lib.get(b"cuDevResourceGenerateDesc\0").ok()?,
                    cuGreenCtxCreate: *lib.get(b"cuGreenCtxCreate\0").ok()?,
                    cuGreenCtxStreamCreate: *lib.get(b"cuGreenCtxStreamCreate\0").ok()?,
                    cuCtxFromGreenCtx: *lib.get(b"cuCtxFromGreenCtx\0").ok()?,
                    cuGraphGetEdges_v2: *lib.get(b"cuGraphGetEdges_v2\0").ok()?,
                    cuGraphNodeGetDependencies_v2: *lib.get(b"cuGraphNodeGetDependencies_v2\0").ok()?,
                    cuGraphNodeGetDependentNodes_v2: *lib.get(b"cuGraphNodeGetDependentNodes_v2\0").ok()?,
                    cuGraphAddDependencies_v2: *lib.get(b"cuGraphAddDependencies_v2\0").ok()?,
                    _lib: lib,
                })
            }
        })
        .as_ref()
}
