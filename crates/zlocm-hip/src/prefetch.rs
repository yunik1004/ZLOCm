//! Dynamic launch-time L2 prefetch regions from the ROCm 7.14 HIP ABI.

use crate::imp::ctx;
use std::ffi::{CString, c_int, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUfunction, CUresult, CUstream, Driver};
use zlocm_hip_sys::*;

pub(crate) const LAUNCH_ATTRIBUTE: hipLaunchAttributeID = 1024;
pub(crate) const DEVICE_ATTRIBUTE: hipDeviceAttribute_t = 10022;
const REGIONS: usize = 2;
const AMD_UNIT: usize = 256;
// Request each sector, including on NVIDIA devices with sectorized L2 cache lines.
const SECTOR_BYTES: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawRegion {
    address: *const c_void,
    stride: usize,
    width: usize,
    height: usize,
}

#[repr(C)]
struct RawConfig {
    count: u32,
    temporal: u32,
    regions: [RawRegion; REGIONS],
}

const _: () = {
    assert!(size_of::<RawRegion>() == 32);
    assert!(size_of::<RawConfig>() == 72);
    assert!(std::mem::offset_of!(RawConfig, regions) == 8);
};

#[derive(Clone, Copy, Default)]
struct Region {
    address: u64,
    stride: u32,
    columns: u32,
    sectors: u32,
    high: u32,
}

pub(crate) struct Config {
    regions: [Region; REGIONS],
    count: usize,
}

impl Region {
    fn new(address: u64, stride: usize, width: usize, height: usize, high: u32) -> Result<Self, hipError_t> {
        if address == 0
            || !address.is_multiple_of(AMD_UNIT as u64)
            || width == 0
            || !width.is_multiple_of(AMD_UNIT)
            || width / AMD_UNIT > 1 << 11
            || !(1..=1 << 16).contains(&height)
            || !stride.is_multiple_of(AMD_UNIT)
            || stride / AMD_UNIT >= 1 << 24
            || address.checked_add(((height - 1) * stride + width) as u64).is_none()
            || high > 1
        {
            return Err(hipErrorInvalidValue);
        }
        let columns = width / SECTOR_BYTES;
        Ok(Self { address, stride: stride as u32, columns: columns as u32, sectors: (columns * height) as u32, high })
    }
}

/// The gfx1250 limit when the CUDA device supports both native L2 eviction policies used by HIP.
pub(crate) fn max_regions(device: c_int) -> Result<usize, hipError_t> {
    Ok(
        if ctx::profile().family == zlocm_isa::Family::Gfx12
            && ctx::attribute(device, zlocm_cuda::attr::COMPUTE_CAPABILITY_MAJOR)? >= 8
        {
            REGIONS
        } else {
            0
        },
    )
}

/// # Safety
/// `attr` is a prefetch attribute with its config pointer initialized.
pub(crate) unsafe fn pointer(attr: &hipLaunchAttribute) -> *const c_void {
    // SAFETY: the calling launch parser has selected LAUNCH_ATTRIBUTE, which carries a config pointer.
    unsafe { (&raw const attr.__bindgen_anon_1).cast::<*const c_void>().read() }
}

/// Reads only the regions the caller declared, and validates the native gfx1250 descriptor limits.
///
/// # Safety
/// For a non-null `pointer`, the two header fields and each declared region are initialized and readable.
pub(crate) unsafe fn config(pointer: *const c_void) -> Result<Config, hipError_t> {
    if pointer.is_null() {
        return Err(hipErrorInvalidValue);
    }
    let max = max_regions(ctx::current())?;
    if max == 0 {
        return Err(hipErrorNotSupported);
    }
    let raw = pointer.cast::<RawConfig>();
    // SAFETY: the two fields are initialized even if the count fails validation.
    let (count, high) = unsafe { ((*raw).count as usize, (*raw).temporal) };
    if !(1..=max).contains(&count) || high > 1 {
        return Err(hipErrorInvalidValue);
    }
    let mut regions = [Region::default(); REGIONS];
    for (i, region) in regions[..count].iter_mut().enumerate() {
        // SAFETY: this declared region is initialized. Unused regions may be uninitialized.
        let RawRegion { address, stride, width, height } =
            unsafe { (&raw const (*raw).regions).cast::<RawRegion>().add(i).read() };
        if stride < width {
            return Err(hipErrorInvalidValue);
        }
        *region = Region::new(address as u64, stride, width, height, high)?;
    }
    Ok(Config { regions, count })
}

/// Normalizes AQL regions while retaining the temporal policy of each tile.
pub(crate) fn aql_config(source: &[AqlPrefetchRegion; REGIONS]) -> Result<Config, hipError_t> {
    let mut regions = [Region::default(); REGIONS];
    let mut count = 0;
    for r in source.iter().filter(|r| r.width != 0) {
        regions[count] = Region::new(r.address, r.stride as usize, r.width as usize, r.height as usize, r.high)?;
        count += 1;
    }
    if count == 0 {
        return Err(hipErrorInvalidValue);
    }
    if count > max_regions(ctx::current())? {
        return Err(hipErrorNotSupported);
    }
    Ok(Config { regions, count })
}

const PTX: &str = "
.version 7.4
.target sm_80
.address_size 64
.visible .entry zlocm_prefetch_l2(.param .u64 base, .param .u32 stride, .param .u32 columns,
                                  .param .u32 sectors, .param .u32 high) {
    .reg .pred %done, %retain;
    .reg .b32 %r<11>;
    .reg .b64 %base, %address;
    ld.param.u64 %base, [base];
    cvta.to.global.u64 %base, %base;
    ld.param.u32 %r0, [stride];
    ld.param.u32 %r1, [columns];
    ld.param.u32 %r2, [sectors];
    ld.param.u32 %r3, [high];
    setp.ne.u32 %retain, %r3, 0;
    mov.u32 %r4, %ctaid.x;
    mov.u32 %r5, %ntid.x;
    mov.u32 %r6, %tid.x;
    mad.lo.u32 %r7, %r4, %r5, %r6;
    mov.u32 %r8, %nctaid.x;
    mul.lo.u32 %r8, %r8, %r5;
next:
    setp.ge.u32 %done, %r7, %r2;
    @%done ret;
    div.u32 %r9, %r7, %r1;
    rem.u32 %r10, %r7, %r1;
    mad.wide.u32 %address, %r9, %r0, %base;
    mad.wide.u32 %address, %r10, 32, %address;
    @%retain prefetch.global.L2::evict_last [%address];
    @!%retain prefetch.global.L2::evict_normal [%address];
    add.u32 %r7, %r7, %r8;
    bra next;
}
";

/// Loads the prefetch entry on the current device's primary context.
pub(crate) fn kernel(d: &Driver) -> Result<CUfunction, hipError_t> {
    static KERNELS: Mutex<Vec<(c_int, usize)>> = Mutex::new(Vec::new());
    let mut kernels = KERNELS.lock().unwrap();
    let device = ctx::current();
    if let Some(&(_, f)) = kernels.iter().find(|&&(dev, _)| dev == device) {
        return Ok(f as CUfunction);
    }
    let ptx = CString::new(PTX).unwrap();
    let mut module = std::ptr::null_mut();
    // SAFETY: CUDA loads text in the bound primary context. The module is kept with that context.
    ctx::check(unsafe {
        (d.cuModuleLoadDataEx)(&mut module, ptx.as_ptr().cast(), 0, std::ptr::null_mut(), std::ptr::null_mut())
    })?;
    let mut function = std::ptr::null_mut();
    // SAFETY: the module defines this entry and `function` is a writable output.
    let result = unsafe { (d.cuModuleGetFunction)(&mut function, module, c"zlocm_prefetch_l2".as_ptr()) };
    if result != 0 {
        // SAFETY: this module is still owned by this call and no kernel has used it.
        unsafe { (d.cuModuleUnload)(module) };
        return Err(ctx::hip(result));
    }
    kernels.push((device, function as usize));
    Ok(function)
}

/// Enqueues the cache operations on the stream that will run the user kernel.
pub(crate) fn enqueue(d: &Driver, f: CUfunction, stream: CUstream, config: &Config) -> CUresult {
    const THREADS: u32 = 128;
    for r in &config.regions[..config.count] {
        let mut params = [
            (&raw const r.address).cast_mut().cast(),
            (&raw const r.stride).cast_mut().cast(),
            (&raw const r.columns).cast_mut().cast(),
            (&raw const r.sectors).cast_mut().cast(),
            (&raw const r.high).cast_mut().cast(),
        ];
        let grid = r.sectors.div_ceil(THREADS).min(1024);
        // SAFETY: CUDA copies the validated launch parameters synchronously.
        let status = unsafe {
            (d.cuLaunchKernel)(f, grid, 1, 1, THREADS, 1, 1, 0, stream, params.as_mut_ptr(), std::ptr::null_mut())
        };
        if status != 0 {
            return status;
        }
    }
    0
}
