//! hipFile's private fast path, backed by NVIDIA GPUDirect Storage. The SDK owns the POSIX fallback and uses it
//! according to `HIPFILE_ALLOW_COMPAT_MODE` when a direct request reports `ENODEV`.

use super::ctx;
use libloading::Library;
use std::ffi::{c_int, c_uint, c_void};
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use zlocm_hip_sys::*;

/// The handle passed by value by ROCm's `hip_storage.h` and hipFile.
#[repr(C)]
union FileHandle {
    fd: c_int,
    pad: [u8; 8],
    handle: *mut c_void,
}

#[repr(C)]
struct CuFileDescriptor {
    kind: c_int,
    handle: FileHandle,
    fs_ops: *const c_void,
}

#[repr(C)]
#[derive(Default)]
struct CuFileNvfsProperties {
    major_version: c_uint,
    minor_version: c_uint,
    poll_threshold: usize,
    max_direct_io: usize,
    status_flags: c_uint,
    control_flags: c_uint,
}

#[repr(C)]
#[derive(Default)]
struct CuFileDriverProperties {
    nvfs: CuFileNvfsProperties,
    feature_flags: c_uint,
    max_device_cache: c_uint,
    per_buffer_cache: c_uint,
    max_device_pinned_memory: c_uint,
    max_batch_io: c_uint,
    max_batch_io_timeout_ms: c_uint,
}

#[repr(C)]
struct CuFileError {
    code: c_int,
    cuda_error: c_int,
}

const CU_FILE_HANDLE_TYPE_OPAQUE_FD: c_int = 1;
const CU_FILE_ALLOW_COMPAT_MODE: c_uint = 1 << 1;
const CU_FILE_DRIVER_ALREADY_OPEN: c_int = 5026;
const CUFILE_PARAM_PROPERTIES_ALLOW_COMPAT_MODE: c_int = 1;
const CUFILE_PARAM_FORCE_COMPAT_MODE: c_int = 2;
const GDS_ALIGNMENT: usize = 4096;

struct CuFile {
    _lib: Library,
    register: unsafe extern "C" fn(*mut *mut c_void, *const CuFileDescriptor) -> CuFileError,
    deregister: unsafe extern "C" fn(*mut c_void),
    read: unsafe extern "C" fn(*mut c_void, *mut c_void, usize, libc::off_t, libc::off_t) -> isize,
    write: unsafe extern "C" fn(*mut c_void, *const c_void, usize, libc::off_t, libc::off_t) -> isize,
}

impl CuFile {
    fn direct() -> Option<&'static Self> {
        static DIRECT: OnceLock<Option<CuFile>> = OnceLock::new();
        DIRECT.get_or_init(Self::open_direct).as_ref()
    }

    fn open_direct() -> Option<Self> {
        // SAFETY: cuFile's initialization and functions have the signatures in cufile.h. The library stays loaded
        // for the lifetime of the driver, which is shared by all cuFile users in this process.
        unsafe {
            let lib = zlocm_entry::open_nvidia("libcufile.so.0").ok()?;
            let open = lib.get::<unsafe extern "C" fn() -> CuFileError>(b"cuFileDriverOpen").ok()?;
            let properties = lib
                .get::<unsafe extern "C" fn(*mut CuFileDriverProperties) -> CuFileError>(b"cuFileDriverGetProperties")
                .ok()?;
            let register = *lib.get(b"cuFileHandleRegister").ok()?;
            let deregister = *lib.get(b"cuFileHandleDeregister").ok()?;
            let read = *lib.get(b"cuFileRead").ok()?;
            let write = *lib.get(b"cuFileWrite").ok()?;
            let code = open().code;
            if !matches!(code, 0 | CU_FILE_DRIVER_ALREADY_OPEN) {
                return None;
            }
            let mut props = CuFileDriverProperties::default();
            // NVIDIA may use a host bounce buffer in compatibility mode. Require the effective cuFile configuration
            // to disable it so that only hipFile can select the POSIX fallback.
            if properties(&mut props).code != 0
                || props.nvfs.control_flags & CU_FILE_ALLOW_COMPAT_MODE != 0
                || !direct_parameters(&lib)
            {
                // v2 releases this successful open's reference while preserving other users of the driver.
                if code == 0
                    && let Ok(close) = lib.get::<unsafe extern "C" fn() -> CuFileError>(b"cuFileDriverClose_v2")
                {
                    close();
                }
                return None;
            }
            Some(Self { register, deregister, read, write, _lib: lib })
        }
    }

    fn registered(&self, fd: c_int) -> Result<RegisteredFile<'_>, c_int> {
        // SAFETY: `fcntl` validates `fd`. Each operation registers its own descriptor so simultaneous operations
        // and other users of the original descriptor do not share registration ownership.
        let duplicate = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
        if duplicate < 0 {
            return Err(last_errno());
        }
        // SAFETY: `fcntl` returned a new owned descriptor.
        let fd = unsafe { OwnedFd::from_raw_fd(duplicate) };
        let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) };
        if flags < 0 {
            return Err(last_errno());
        }
        if flags & libc::O_DIRECT == 0 {
            return Err(libc::ENODEV);
        }
        if !local_direct_storage(&fd)? {
            return Err(libc::ENODEV);
        }
        let mut opaque = FileHandle { pad: [0; 8] };
        opaque.fd = fd.as_raw_fd();
        let descriptor = CuFileDescriptor { kind: CU_FILE_HANDLE_TYPE_OPAQUE_FD, handle: opaque, fs_ops: null() };
        let mut file = null_mut();
        // SAFETY: the descriptor stays open until the cuFile handle is deregistered.
        let result = unsafe { (self.register)(&mut file, &descriptor) };
        if result.code != 0 {
            return Err(cufile_errno(result.code));
        }
        if file.is_null() {
            return Err(libc::EIO);
        }
        Ok(RegisteredFile { api: self, file, _fd: fd })
    }
}

fn direct_parameters(lib: &Library) -> bool {
    // SAFETY: this is the optional parameter getter from cufile.h.
    if let Ok(get_bool) =
        unsafe { lib.get::<unsafe extern "C" fn(c_int, *mut bool) -> CuFileError>(b"cuFileGetParameterBool") }
    {
        [CUFILE_PARAM_PROPERTIES_ALLOW_COMPAT_MODE, CUFILE_PARAM_FORCE_COMPAT_MODE].into_iter().all(|parameter| {
            let mut enabled = false;
            // SAFETY: both parameters are defined by cuFile and the output points to a writable bool.
            let status = unsafe { get_bool(parameter, &mut enabled) };
            status.code == 0 && !enabled
        })
    } else {
        std::env::var_os("CUFILE_FORCE_COMPAT_MODE").is_none_or(|value| value == "false" || value == "0")
    }
}

/// The local filesystems and block devices handled by hipFile's direct backend. Other cuFile filesystem backends
/// have independent policies for host staging and are left to hipFile.
fn local_direct_storage(fd: &OwnedFd) -> Result<bool, c_int> {
    let mut filesystem = MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the descriptor is open and the buffer has space for the kernel's statfs result.
    if unsafe { libc::fstatfs(fd.as_raw_fd(), filesystem.as_mut_ptr()) } != 0 {
        return Err(last_errno());
    }
    let filesystem = unsafe { filesystem.assume_init() };
    if matches!(filesystem.f_type, libc::EXT4_SUPER_MAGIC | libc::XFS_SUPER_MAGIC) {
        return Ok(true);
    }
    let mut stat = MaybeUninit::<libc::stat>::uninit();
    // SAFETY: fstat only writes the supplied buffer.
    if unsafe { libc::fstat(fd.as_raw_fd(), stat.as_mut_ptr()) } != 0 {
        return Err(last_errno());
    }
    Ok(unsafe { stat.assume_init() }.st_mode & libc::S_IFMT == libc::S_IFBLK)
}

struct RegisteredFile<'a> {
    api: &'a CuFile,
    file: *mut c_void,
    _fd: OwnedFd,
}

impl Drop for RegisteredFile<'_> {
    fn drop(&mut self) {
        // SAFETY: this handle was registered once and the descriptor is still open.
        unsafe { (self.api.deregister)(self.file) };
    }
}

fn last_errno() -> c_int {
    std::io::Error::last_os_error().raw_os_error().filter(|&error| error != 0).unwrap_or(libc::EIO)
}

fn cufile_errno(code: c_int) -> c_int {
    match code {
        // Driver, platform, GPU, filesystem, or descriptor do not allow GDS.
        5001 | 5004..=5009 | 5018..=5020 | 5029 | 5033 | 5034 => libc::ENODEV,
        // Invalid pointer, mapping, argument, or CUDA context.
        5012..=5017 | 5022 | 5047 => libc::EINVAL,
        5025 => libc::EACCES,
        5036 | 5043 => libc::ENOMEM,
        _ => libc::EIO,
    }
}

fn transfer_result(result: isize) -> Result<u64, c_int> {
    match result {
        0.. => Ok(result as u64),
        -1 => Err(last_errno()),
        _ => Err(cufile_errno(c_int::try_from(result.saturating_neg()).unwrap_or(0))),
    }
}

fn device_buffer(driver: &zlocm_cuda::Driver, pointer: *mut c_void) -> Result<bool, hipError_t> {
    let mut kind = 0;
    let mut managed = 0;
    // SAFETY: CUDA reads the address as a device pointer and writes one integer to each output.
    unsafe {
        ctx::check((driver.cuPointerGetAttribute)(
            (&raw mut kind).cast(),
            zlocm_cuda::pointer_attr::MEMORY_TYPE,
            pointer as u64,
        ))?;
        ctx::check((driver.cuPointerGetAttribute)(
            (&raw mut managed).cast(),
            zlocm_cuda::pointer_attr::IS_MANAGED,
            pointer as u64,
        ))?;
    }
    Ok(kind == zlocm_cuda::memory_type::DEVICE && managed == 0)
}

unsafe fn transfer(
    write: bool,
    handle: FileHandle,
    pointer: *mut c_void,
    size: u64,
    offset: i64,
    transferred: *mut u64,
    status: *mut c_int,
) -> hipError_t {
    // SAFETY: hipFile supplies two separate, writable outputs for the completed size and I/O status.
    let (Some(transferred), Some(status)) = (unsafe { transferred.as_mut() }, unsafe { status.as_mut() }) else {
        return hipErrorInvalidValue;
    };
    *transferred = 0;
    *status = 0;
    if pointer.is_null() || offset < 0 || size > (i64::MAX - offset) as u64 {
        return hipErrorInvalidValue;
    }
    // SAFETY: the HIP/hipFile ABI passes a Linux file descriptor in the union.
    let fd = unsafe { handle.fd };
    if fd < 0 {
        *status = -libc::EBADF;
        return hipSuccess;
    }
    // cuFile can use POSIX I/O for unaligned writes depending on filesystem settings. Only issue aligned requests
    // through this path, leaving unaligned transfer selection to hipFile.
    if (pointer as usize | size as usize | offset as usize) & (GDS_ALIGNMENT - 1) != 0 {
        *status = -libc::ENODEV;
        return hipSuccess;
    }
    let Some(api) = CuFile::direct() else {
        *status = -libc::ENODEV;
        return hipSuccess;
    };
    let driver = ctx::tri!(ctx::bind());
    if !ctx::tri!(device_buffer(driver, pointer)) {
        return hipErrorInvalidDevicePointer;
    }
    match api.registered(fd).and_then(|registered| {
        // SAFETY: CUDA verified the device memory type, and the caller supplies a live allocation and its span.
        let count = unsafe {
            if write {
                (api.write)(registered.file, pointer.cast_const(), size as usize, offset, 0)
            } else {
                (api.read)(registered.file, pointer, size as usize, offset, 0)
            }
        };
        // Capture errno before deregistration can change it.
        transfer_result(count)
    }) {
        Ok(count) => *transferred = count,
        Err(error) => *status = -error,
    }
    hipSuccess
}

unsafe extern "C" fn read(
    handle: FileHandle,
    pointer: *mut c_void,
    size: u64,
    offset: i64,
    transferred: *mut u64,
    status: *mut c_int,
) -> hipError_t {
    crate::entry::call("hipAmdFileRead", || unsafe {
        transfer(false, handle, pointer, size, offset, transferred, status)
    })
}

unsafe extern "C" fn write(
    handle: FileHandle,
    pointer: *mut c_void,
    size: u64,
    offset: i64,
    transferred: *mut u64,
    status: *mut c_int,
) -> hipError_t {
    crate::entry::call("hipAmdFileWrite", || unsafe {
        transfer(true, handle, pointer, size, offset, transferred, status)
    })
}

pub(super) fn proc_address(name: &str) -> Option<*mut c_void> {
    match name {
        "hipAmdFileRead" => Some(read as *mut c_void),
        "hipAmdFileWrite" => Some(write as *mut c_void),
        _ => None,
    }
}
