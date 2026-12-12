//! The CUDA driver as zlocm-fft uses it (zlocm-cuda's table): HIP's current device, scoped switches to a device's
//! primary context, memory and copies. Device pointers are CUDA's, as libamdhip64 passes them through.

use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_cuda::{CUDA_SUCCESS, CUcontext, CUdeviceptr, CUresult, CUstream, driver, memory_type, pointer_attr};

/// A CUDA driver failure (`CUresult`), or no driver.
pub type Result<T> = std::result::Result<T, CUresult>;

/// `CUDA_ERROR_NOT_INITIALIZED`.
const NOT_INITIALIZED: CUresult = 3;

pub fn check(r: CUresult) -> Result<()> {
    if r == CUDA_SUCCESS { Ok(()) } else { Err(r) }
}

fn d() -> Result<&'static zlocm_cuda::Driver> {
    let d = driver().map_err(|_| NOT_INITIALIZED)?;
    static INIT: OnceLock<CUresult> = OnceLock::new();
    // SAFETY: initializes the driver; repeated calls do nothing.
    check(*INIT.get_or_init(|| unsafe { (d.cuInit)(0) }))?;
    Ok(d)
}

/// The address of the HIP runtime's function `name` (NUL-terminated): in the libamdhip64 the process has loaded, else
/// among the process's global symbols (where a program linking the HIP runtime statically has it).
fn hip_symbol(name: &[u8]) -> Option<usize> {
    use libloading::os::unix::{Library, RTLD_LAZY};
    const RTLD_NOLOAD: std::ffi::c_int = 4;
    // SAFETY: opens a library the process has loaded (running no initializer), or the process itself; only an
    // address is taken, and neither is closed while it may be called (the handles are leaked).
    unsafe {
        let lib =
            Library::open(Some("libamdhip64.so.7"), RTLD_LAZY | RTLD_NOLOAD).or_else(|_| Ok::<_, ()>(Library::this()));
        let lib = lib.ok()?;
        let f = lib.get::<*mut c_void>(name).ok().map(|f| *f as usize);
        std::mem::forget(lib);
        f.filter(|&f| f != 0)
    }
}

/// `hipGetDevice` of the HIP runtime the process has, if any.
fn hip_get_device() -> Option<unsafe extern "C" fn(*mut c_int) -> c_int> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let f = *F.get_or_init(|| hip_symbol(b"hipGetDevice\0"));
    // SAFETY: the address of hipGetDevice, which stays loaded.
    f.map(|f| unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_int) -> c_int>(f) })
}

/// libamdhip64's `zlocmLaunchWithFunction` (zlocm-hip's `callback.rs`), through its `hipGetProcAddress`: launches a
/// kernel of a code object of zlocm's own that calls a device function of the program's.
pub fn launch_with_function() -> Option<unsafe extern "C" fn(*const LaunchRequest) -> c_int> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let f = *F.get_or_init(|| {
        type GetProc = unsafe extern "C" fn(*const std::ffi::c_char, *mut *mut c_void, c_int, u64, *mut c_int) -> c_int;
        let get = hip_symbol(b"hipGetProcAddress\0")?;
        // SAFETY: hipGetProcAddress's signature; it writes the function's address.
        let get = unsafe { std::mem::transmute::<usize, GetProc>(get) };
        let mut f = std::ptr::null_mut();
        // SAFETY: a NUL-terminated name; the status pointer may be null.
        let r = unsafe { get(c"zlocmLaunchWithFunction".as_ptr(), &mut f, 70_200_000, 0, std::ptr::null_mut()) };
        (r == 0 && !f.is_null()).then_some(f as usize)
    });
    // SAFETY: the address of zlocmLaunchWithFunction, of that signature, in a library that stays loaded.
    f.map(|f| unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*const LaunchRequest) -> c_int>(f) })
}

/// zlocm-hip's `callback::Request`.
#[repr(C)]
pub struct LaunchRequest {
    pub code: *const u8,
    pub code_bytes: usize,
    pub kernel: *const std::ffi::c_char,
    pub function: u64,
    pub args: *const u8,
    pub args_bytes: usize,
    pub grid: u32,
    pub block: u32,
    pub stream: CUstream,
}

/// The current device: HIP's when libamdhip64 is loaded (it makes its device's context current lazily), else the
/// current context's, else 0.
pub fn current() -> c_int {
    if let Some(f) = hip_get_device() {
        let mut dev = 0;
        // SAFETY: writes the device.
        if unsafe { f(&mut dev) } == 0 {
            return dev;
        }
    }
    let Ok(d) = d() else { return 0 };
    let (mut ctx, mut dev) = (std::ptr::null_mut(), 0);
    // SAFETY: writes the current context (null when there is none), then its device.
    unsafe {
        if (d.cuCtxGetCurrent)(&mut ctx) != CUDA_SUCCESS
            || ctx.is_null()
            || (d.cuCtxGetDevice)(&mut dev) != CUDA_SUCCESS
        {
            return 0;
        }
    }
    dev
}

/// The primary context of `device`, retained for the life of the process.
fn primary(device: c_int) -> Result<CUcontext> {
    let d = d()?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the context; retaining again only counts up, and it is never released.
    check(unsafe { (d.cuDevicePrimaryCtxRetain)(&mut ctx, device) })?;
    Ok(ctx)
}

/// `device`'s primary context made current until dropped, the previous one current again then.
pub struct Scope(CUcontext);

impl Scope {
    pub fn enter(device: c_int) -> Result<Self> {
        let d = d()?;
        let mut previous = std::ptr::null_mut();
        // SAFETY: writes the current context.
        check(unsafe { (d.cuCtxGetCurrent)(&mut previous) })?;
        let ctx = primary(device)?;
        // SAFETY: a context retained for the process.
        check(unsafe { (d.cuCtxSetCurrent)(ctx) })?;
        Ok(Self(previous))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Ok(d) = d() {
            // SAFETY: the context current before, still alive (primary contexts are never released).
            unsafe { (d.cuCtxSetCurrent)(self.0) };
        }
    }
}

/// `bytes` of device memory in the current context (null for 0 bytes).
pub fn alloc(bytes: usize) -> Result<CUdeviceptr> {
    if bytes == 0 {
        return Ok(0);
    }
    let d = d()?;
    let mut p = 0;
    // SAFETY: writes the allocation.
    check(unsafe { (d.cuMemAlloc_v2)(&mut p, bytes) })?;
    Ok(p)
}

/// Frees memory of `alloc` (nothing for null).
pub fn free(p: CUdeviceptr) {
    if p != 0
        && let Ok(d) = d()
    {
        // SAFETY: an allocation of `alloc`, freed once.
        unsafe { (d.cuMemFree_v2)(p) };
    }
}

/// `bytes` of device memory ordered on `stream`.
pub fn alloc_async(bytes: usize, stream: CUstream) -> Result<CUdeviceptr> {
    if bytes == 0 {
        return Ok(0);
    }
    let d = d()?;
    let mut p = 0;
    // SAFETY: writes the allocation.
    check(unsafe { (d.cuMemAllocAsync)(&mut p, bytes, stream) })?;
    Ok(p)
}

/// Frees memory of `alloc_async` once `stream`'s work before reaches it.
pub fn free_async(p: CUdeviceptr, stream: CUstream) {
    if p != 0
        && let Ok(d) = d()
    {
        // SAFETY: an allocation of `alloc_async`, freed once.
        unsafe { (d.cuMemFreeAsync)(p, stream) };
    }
}

/// Copies `bytes` from `src` to `dst` (any memory: unified addressing tells where), ordered on `stream`.
///
/// # Safety
/// Both ranges are valid for the copy.
pub unsafe fn copy_async(dst: u64, src: u64, bytes: usize, stream: CUstream) -> Result<()> {
    if bytes == 0 {
        return Ok(());
    }
    let d = d()?;
    // SAFETY: the caller's.
    check(unsafe { (d.cuMemcpyAsync)(dst, src, bytes, stream) })
}

/// Copies `bytes` from `src` to `dst` (any memory), synchronously.
///
/// # Safety
/// Both ranges are valid for the copy.
pub unsafe fn copy(dst: u64, src: u64, bytes: usize) -> Result<()> {
    if bytes == 0 {
        return Ok(());
    }
    let d = d()?;
    // SAFETY: the caller's.
    check(unsafe { (d.cuMemcpy)(dst, src, bytes) })
}

/// Copies `rows` rows of `width` bytes from `src` (rows `src_pitch` bytes apart) to `dst` (`dst_pitch` apart),
/// synchronously.
///
/// # Safety
/// Both ranges are valid for the copy.
pub unsafe fn copy_2d(dst: u64, dst_pitch: usize, src: u64, src_pitch: usize, width: usize, rows: usize) -> Result<()> {
    if width == 0 || rows == 0 {
        return Ok(());
    }
    let d = d()?;
    let m = zlocm_cuda::Memcpy2D {
        src_x_in_bytes: 0,
        src_y: 0,
        src_memory_type: memory_type::UNIFIED,
        src_host: std::ptr::null(),
        src_device: src,
        src_array: std::ptr::null_mut(),
        src_pitch,
        dst_x_in_bytes: 0,
        dst_y: 0,
        dst_memory_type: memory_type::UNIFIED,
        dst_host: std::ptr::null_mut(),
        dst_device: dst,
        dst_array: std::ptr::null_mut(),
        dst_pitch,
        width_in_bytes: width,
        height: rows,
    };
    // SAFETY: the caller's.
    check(unsafe { (d.cuMemcpy2D_v2)(&m) })
}

/// Waits for `stream`'s work.
pub fn synchronize(stream: CUstream) -> Result<()> {
    let d = d()?;
    // SAFETY: a stream the caller passed (null: the legacy default stream).
    check(unsafe { (d.cuStreamSynchronize)(stream) })
}

/// What memory a pointer is, as hipFFTW tells host data (to be staged through device buffers) from device data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    /// Memory the CUDA driver does not know: pageable host memory.
    Unregistered,
    /// Page-locked host memory.
    Host,
    Device(c_int),
    Managed,
}

/// What `p` points at. `cuPointerGetAttributes` answers for any address, without the error `cuPointerGetAttribute`
/// returns for memory CUDA does not know (memory type 0).
pub fn memory(p: *const c_void) -> Memory {
    let Ok(d) = d() else { return Memory::Unregistered };
    let (mut kind, mut managed, mut ordinal) = (0u32, 0i32, 0i32);
    let mut attrs = [pointer_attr::MEMORY_TYPE, pointer_attr::IS_MANAGED, pointer_attr::DEVICE_ORDINAL];
    let mut data: [*mut c_void; 3] = [(&raw mut kind).cast(), (&raw mut managed).cast(), (&raw mut ordinal).cast()];
    // SAFETY: each data pointer is to a value of its attribute's type.
    if unsafe { (d.cuPointerGetAttributes)(3, attrs.as_mut_ptr(), data.as_mut_ptr(), p as u64) } != CUDA_SUCCESS {
        return Memory::Unregistered;
    }
    match kind {
        0 => Memory::Unregistered,
        _ if managed != 0 => Memory::Managed,
        memory_type::HOST => Memory::Host,
        _ => Memory::Device(ordinal),
    }
}

/// `bytes` of page-locked host memory, mapped and portable as HIP allocates it.
pub fn alloc_host(bytes: usize) -> Result<*mut c_void> {
    let d = d()?;
    let mut p = std::ptr::null_mut();
    // SAFETY: writes the allocation. CU_MEMHOSTALLOC_PORTABLE | CU_MEMHOSTALLOC_DEVICEMAP.
    check(unsafe { (d.cuMemHostAlloc)(&mut p, bytes, 0x1 | 0x2) })?;
    Ok(p)
}

/// Frees memory of `alloc_host`.
///
/// # Safety
/// `p` came from `alloc_host` and is freed once.
pub unsafe fn free_host(p: *mut c_void) {
    if let Ok(d) = d() {
        // SAFETY: the caller's.
        unsafe { (d.cuMemFreeHost)(p) };
    }
}
