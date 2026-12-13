//! Entry points added after the ROCm headers used for the generated dispatch tables.

#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use super::conv::location;
use super::ctx::{self, tri};
use crate::entry::call;
use crate::kernel::Function;
use std::ffi::{c_char, c_int, c_void};
use zlocm_hip_sys::*;

macro_rules! discard {
    ($name:ident, $ptr:ty) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            ptrs: *mut $ptr,
            sizes: *mut usize,
            count: usize,
            flags: u64,
            stream: hipStream_t,
        ) -> hipError_t {
            call(stringify!($name), || {
                let _capture = tri!(super::capture::supported());
                let d = tri!(ctx::bind());
                let Some(discard) = d.cuMemDiscardBatchAsync else { return hipErrorNotSupported };
                // SAFETY: HIP and CUDA use the same LP64 representation for the addresses and array sizes.
                ctx::hip(unsafe { discard(ptrs.cast(), sizes, count, flags, stream.cast()) })
            })
        }
    };
}

macro_rules! prefetch {
    ($name:ident, $ptr:ty, $driver:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            ptrs: *mut $ptr,
            sizes: *mut usize,
            count: usize,
            locations: *mut hipMemLocation,
            indices: *mut usize,
            location_count: usize,
            flags: u64,
            stream: hipStream_t,
        ) -> hipError_t {
            call(stringify!($name), || {
                let _capture = tri!(super::capture::supported());
                let d = tri!(ctx::bind());
                let Some(prefetch) = d.$driver else { return hipErrorNotSupported };
                // SAFETY: addresses and locations have identical HIP and CUDA layouts and location values.
                ctx::hip(unsafe {
                    prefetch(ptrs.cast(), sizes, count, locations.cast(), indices, location_count, flags, stream.cast())
                })
            })
        }
    };
}

discard!(hipMemDiscardBatchAsync, *mut c_void);
discard!(hipDrvMemDiscardBatchAsync, hipDeviceptr_t);
prefetch!(hipMemPrefetchBatchAsync, *mut c_void, cuMemPrefetchBatchAsync);
prefetch!(hipMemDiscardAndPrefetchBatchAsync, *mut c_void, cuMemDiscardAndPrefetchBatchAsync);
prefetch!(hipDrvMemDiscardAndPrefetchBatchAsync, hipDeviceptr_t, cuMemDiscardAndPrefetchBatchAsync);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipMemGetMemPool(
    pool: *mut hipMemPool_t,
    loc: *const hipMemLocation,
    kind: hipMemAllocationType,
) -> hipError_t {
    call("hipMemGetMemPool", || {
        // SAFETY: the caller either supplies a readable location or a null pointer.
        let Some(loc) = (unsafe { loc.as_ref() }) else { return hipErrorInvalidValue };
        if pool.is_null() {
            return hipErrorInvalidValue;
        }
        let d = tri!(ctx::initialized());
        match d.cuMemGetMemPool {
            Some(get) => ctx::hip(unsafe { get(pool.cast(), &mut location(*loc), kind as c_int) }),
            None if loc.type_ == hipMemLocationTypeDevice && kind == hipMemAllocationTypePinned => unsafe {
                super::hipDeviceGetMemPool(pool, loc.id)
            },
            None => hipErrorNotSupported,
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipMemSetMemPool(
    loc: *const hipMemLocation,
    kind: hipMemAllocationType,
    pool: hipMemPool_t,
) -> hipError_t {
    call("hipMemSetMemPool", || {
        // SAFETY: the caller either supplies a readable location or a null pointer.
        let Some(loc) = (unsafe { loc.as_ref() }) else { return hipErrorInvalidValue };
        let d = tri!(ctx::initialized());
        match d.cuMemSetMemPool {
            Some(set) => ctx::hip(unsafe { set(&mut location(*loc), kind as c_int, pool.cast()) }),
            None if loc.type_ == hipMemLocationTypeDevice && kind == hipMemAllocationTypePinned => unsafe {
                super::hipDeviceSetMemPool(loc.id, pool)
            },
            None => hipErrorNotSupported,
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipGetProcAddress_spt(
    symbol: *const c_char,
    address: *mut *mut c_void,
    version: c_int,
    flags: u64,
    status: *mut hipDriverProcAddressQueryResult,
) -> hipError_t {
    call("hipGetProcAddress_spt", || {
        let flags = if flags == hipEnableDefault as u64 { hipEnablePerThreadDefaultStream as u64 } else { flags };
        // SAFETY: the caller's symbol string and optional output pointers.
        unsafe { super::hipGetProcAddress(symbol, address.as_mut(), version, flags, status) }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipLibraryGetGlobal(
    pointer: *mut *mut c_void,
    bytes: *mut usize,
    library: hipLibrary_t,
    name: *const c_char,
) -> hipError_t {
    call("hipLibraryGetGlobal", || {
        if pointer.is_null() && bytes.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: libraries use the module representation and the output pointers follow the same ABI.
        unsafe { super::hipModuleGetGlobal(pointer, bytes, library.cast(), name) }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipKernelGetFunction(output: *mut hipFunction_t, kernel: hipKernel_t) -> hipError_t {
    call("hipKernelGetFunction", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        let function = tri!(Function::of_handle(kernel.cast()).ok_or(hipErrorInvalidResourceHandle));
        let _program = tri!(function.program());
        *output = kernel.cast();
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipKernelGetParamInfo(
    kernel: hipKernel_t,
    index: usize,
    offset: *mut usize,
    size: *mut usize,
) -> hipError_t {
    call("hipKernelGetParamInfo", || {
        let (Some(offset), Some(size)) = (unsafe { offset.as_mut() }, unsafe { size.as_mut() }) else {
            return hipErrorInvalidValue;
        };
        let function = tri!(Function::of_handle(kernel.cast()).ok_or(hipErrorInvalidResourceHandle));
        let program = tri!(function.program());
        let arg = tri!(
            program.kernels[&function.name]
                .args
                .iter()
                .filter(|arg| !arg.hidden())
                .nth(index)
                .ok_or(hipErrorInvalidValue)
        );
        *offset = arg.offset as usize;
        *size = arg.size as usize;
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipKernelGetAttribute(
    value: *mut c_int,
    attribute: hipFunction_attribute,
    kernel: hipKernel_t,
    device: hipDevice_t,
) -> hipError_t {
    call("hipKernelGetAttribute", || {
        tri!(ctx::check_device(device));
        // SAFETY: the caller supplies a writable scalar or null.
        super::launch::kernel_attribute(unsafe { value.as_mut() }, attribute, kernel.cast(), device)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipKernelSetAttribute(
    attribute: hipFunction_attribute,
    value: c_int,
    kernel: hipKernel_t,
    device: hipDevice_t,
) -> hipError_t {
    call("hipKernelSetAttribute", || {
        tri!(ctx::check_device(device));
        let function = tri!(Function::of_handle(kernel.cast()).ok_or(hipErrorInvalidResourceHandle));
        let program = tri!(function.program());
        super::launch::set_kernel_attribute(&program, &function.name, attribute, value, device)
    })
}

#[repr(C)]
pub struct HipArrayMemoryRequirements {
    alignment: usize,
    size: usize,
}

#[repr(C)]
#[derive(Default)]
struct CudaArrayMemoryRequirements {
    size: usize,
    alignment: usize,
    reserved: [u32; 4],
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipMipmappedArrayGetMemoryRequirements(
    output: *mut HipArrayMemoryRequirements,
    mipmap: hipMipmappedArray_t,
    device: hipDevice_t,
) -> hipError_t {
    call("hipMipmappedArrayGetMemoryRequirements", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        let d = tri!(ctx::bind());
        let Some(get) = d.cuMipmappedArrayGetMemoryRequirements else { return hipErrorNotSupported };
        let mut result = CudaArrayMemoryRequirements::default();
        tri!(ctx::check(unsafe { get((&raw mut result).cast(), mipmap.cast(), device) }));
        *output = HipArrayMemoryRequirements { alignment: result.alignment, size: result.size };
        hipSuccess
    })
}

#[repr(C)]
pub struct HipExternalMipmapDesc {
    offset: u64,
    format: hipChannelFormatDesc,
    extent: hipExtent,
    flags: u32,
    levels: u32,
}

#[repr(C)]
struct CudaExternalMipmapDesc {
    offset: u64,
    desc: HIP_ARRAY3D_DESCRIPTOR,
    levels: u32,
    reserved: [u32; 16],
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExternalMemoryGetMappedMipmappedArray(
    output: *mut hipMipmappedArray_t,
    memory: hipExternalMemory_t,
    desc: *const HipExternalMipmapDesc,
) -> hipError_t {
    call("hipExternalMemoryGetMappedMipmappedArray", || {
        let Some(desc) = (unsafe { desc.as_ref() }) else { return hipErrorInvalidValue };
        if output.is_null() {
            return hipErrorInvalidValue;
        }
        let _capture = tri!(super::capture::supported());
        let d = tri!(ctx::bind());
        let Some(map) = d.cuExternalMemoryGetMappedMipmappedArray else { return hipErrorNotSupported };
        let cuda = CudaExternalMipmapDesc {
            offset: desc.offset,
            desc: tri!(super::arrays::array_3d(&desc.format, desc.extent, desc.flags)),
            levels: desc.levels,
            reserved: [0; 16],
        };
        ctx::hip(unsafe { map(output.cast(), memory.cast(), (&raw const cuda).cast()) })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn hipExtEnableLogging() -> hipError_t {
    call("hipExtEnableLogging", || {
        zlocm_entry::set_log_level(zlocm_entry::Log::Trace);
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn hipExtDisableLogging() -> hipError_t {
    call("hipExtDisableLogging", || {
        zlocm_entry::set_log_level(zlocm_entry::Log::Off);
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn hipExtSetLoggingParams(level: usize, _reserved: usize, mask: usize) -> hipError_t {
    call("hipExtSetLoggingParams", || {
        let log = match level {
            0 => zlocm_entry::Log::Off,
            1..=5 if mask & 1 == 0 => zlocm_entry::Log::Unimplemented,
            1..=5 => zlocm_entry::Log::Trace,
            _ => return hipErrorInvalidValue,
        };
        zlocm_entry::set_log_level(log);
        hipSuccess
    })
}

unsafe fn cluster_occupancy(function: *const c_void, config: *const hipLaunchConfig_t) -> Result<c_int, hipError_t> {
    let config = unsafe { config.as_ref() }.ok_or(hipErrorInvalidValue)?;
    if config.numAttrs != 0 {
        return Err(hipErrorNotSupported);
    }
    let threads = config.blockDim.x.checked_mul(config.blockDim.y).and_then(|xy| xy.checked_mul(config.blockDim.z));
    let threads = threads.and_then(|n| c_int::try_from(n).ok()).filter(|&n| n > 0).ok_or(hipErrorInvalidValue)?;
    let mut blocks = 0;
    let result = unsafe {
        super::hipOccupancyMaxActiveBlocksPerMultiprocessor(&mut blocks, function, threads, config.dynamicSmemBytes)
    };
    if result != hipSuccess {
        return Err(result);
    }
    Ok(blocks)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipOccupancyMaxActiveClusters(
    output: *mut c_int,
    function: *const c_void,
    config: *const hipLaunchConfig_t,
) -> hipError_t {
    call("hipOccupancyMaxActiveClusters", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        let blocks = tri!(unsafe { cluster_occupancy(function, config) });
        let sms = tri!(ctx::attribute(ctx::current(), zlocm_cuda::attr::MULTIPROCESSOR_COUNT));
        *output = blocks * sms;
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipOccupancyMaxPotentialClusterSize(
    output: *mut c_int,
    function: *const c_void,
    config: *const hipLaunchConfig_t,
) -> hipError_t {
    call("hipOccupancyMaxPotentialClusterSize", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        // A HIP cluster on the supported source ISAs contains a single workgroup.
        *output = c_int::from(tri!(unsafe { cluster_occupancy(function, config) }) > 0);
        hipSuccess
    })
}

macro_rules! unavailable {
    ($name:ident($($arg:ident: $ty:ty),* $(,)?)) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> hipError_t {
            crate::entry::unimplemented(stringify!($name))
        }
    };
}

// The module loader tracks managed allocations registered by hipcc. Loading a standalone library does not
// register its managed variables. The record-based profiler requires its own ROCm 7.14 record and chunk ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipLibraryGetManaged(
    pointer: *mut *mut c_void,
    bytes: *mut usize,
    library: hipLibrary_t,
    name: *const c_char,
) -> hipError_t {
    call("hipLibraryGetManaged", || {
        if pointer.is_null() && bytes.is_null() {
            return hipErrorInvalidValue;
        }
        let name = tri!(crate::kernel::c_name(name));
        if name.is_empty() {
            return hipErrorInvalidValue;
        }
        let program = tri!(crate::kernel::Program::of_module(library.cast()));
        let (address, size) = tri!(program.managed_global(&name));
        // SAFETY: either output may be null. The caller owns each supplied output.
        unsafe {
            if let Some(pointer) = pointer.as_mut() {
                *pointer = address as *mut c_void;
            }
            if let Some(bytes) = bytes.as_mut() {
                *bytes = size;
            }
        }
        hipSuccess
    })
}
unavailable!(hipProfilerEnableExt(_first: *mut u64, _state: u64));
unavailable!(hipProfilerDisableExt(_end: *mut u64));
unavailable!(
    hipProfilerGetRecordsExt(
        _chunks: *mut *const *const c_void,
        _count: *mut usize,
        _capacity: *mut usize,
        _total: *mut usize,
    )
);
type ChunkCallback = unsafe extern "C" fn(*const c_void, u32, u32, *mut c_void);
unavailable!(hipProfilerRegisterChunkCallbackExt(_callback: Option<ChunkCallback>, _data: *mut c_void));
