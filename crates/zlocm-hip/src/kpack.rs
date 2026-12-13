//! Load a registered HIPK fat binary from the matching ROCm device archive.

use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::{Mutex, OnceLock};
use zlocm_hip_sys::*;

pub(crate) const MAGIC: u32 = u32::from_le_bytes(*b"HIPK");
const SONAME: &str = "librocm_kpack.so.0";

type Open = unsafe extern "C" fn(*mut *mut c_void) -> c_int;
type Load = unsafe extern "C" fn(
    *mut c_void,
    *const c_void,
    *const c_char,
    u32,
    *const *const c_char,
    usize,
    *mut *mut c_void,
    *mut usize,
) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void);

struct Api {
    // kpack_load_code_object shares its cache safely across threads. The archive library stays loaded for the
    // process because this registration path also runs from destructor-backed library registrations.
    cache: usize,
    load: Load,
    free: Free,
    _library: libloading::Library,
}

impl Api {
    fn open(host: &Path) -> Result<Self, String> {
        let local = host.with_file_name(SONAME);
        let package = host.ancestors().nth(3).map(|site| site.join("_rocm_sdk_core/lib").join(SONAME));
        let paths = std::iter::once(PathBuf::from(SONAME)).chain([local]).chain(package);
        let library = zlocm_entry::open_first(paths.map(|path| path.to_string_lossy().into_owned()))?;
        // SAFETY: signatures are declared in the ROCm kpack runtime's rocm_kpack/kpack.h.
        unsafe {
            let load = *library.get::<Load>(b"kpack_load_code_object\0").map_err(|e| e.to_string())?;
            let free = *library.get::<Free>(b"kpack_free_code_object\0").map_err(|e| e.to_string())?;
            let create = library.get::<Open>(b"kpack_cache_create\0").map_err(|e| e.to_string())?;
            let mut cache = null_mut();
            let status = create(&mut cache);
            if status != 0 || cache.is_null() {
                return Err(format!("kpack_cache_create returned {status}"));
            }
            Ok(Self { cache: cache as usize, load, free, _library: library })
        }
    }
}

fn api(host: &Path) -> Result<&'static Api, hipError_t> {
    static API: OnceLock<Api> = OnceLock::new();
    static INIT: Mutex<()> = Mutex::new(());
    if let Some(api) = API.get() {
        return Ok(api);
    }
    let _lock = INIT.lock().unwrap();
    if API.get().is_none() {
        let api = Api::open(host).map_err(|e| {
            zlocm_entry::warn_once(&format!("HIPK device archives require {SONAME}: {e}"));
            hipErrorNotSupported
        })?;
        let _ = API.set(api);
    }
    Ok(API.get().unwrap())
}

fn host_path(symbol: *const c_void) -> Result<CString, hipError_t> {
    #[repr(C)]
    struct DlInfo {
        filename: *const c_char,
        base: *const c_void,
        symbol: *const c_char,
        address: *const c_void,
    }
    #[link(name = "dl")]
    unsafe extern "C" {
        fn dladdr(address: *const c_void, info: *mut DlInfo) -> c_int;
    }
    let mut info = std::mem::MaybeUninit::<DlInfo>::uninit();
    // SAFETY: dladdr takes an address for lookup and initializes its structure on success.
    let matches = unsafe { dladdr(symbol, info.as_mut_ptr()) };
    if matches == 0 {
        return Err(hipErrorNoBinaryForGpu);
    }
    let filename = unsafe { info.assume_init() }.filename;
    if filename.is_null() {
        return Err(hipErrorNoBinaryForGpu);
    }
    // SAFETY: the caller holds the registration while the binary and dladdr's name remain loaded.
    let name = unsafe { CStr::from_ptr(filename) };
    let path = Path::new(OsStr::from_bytes(name.to_bytes()));
    if path.is_absolute() {
        return Ok(name.to_owned());
    }
    let absolute = std::env::current_dir().map_err(|_| hipErrorNoBinaryForGpu)?.join(path);
    CString::new(absolute.as_os_str().as_encoded_bytes()).map_err(|_| hipErrorNoBinaryForGpu)
}

pub(crate) struct CodeObject {
    pointer: *mut c_void,
    size: usize,
    free: Free,
}

impl CodeObject {
    pub(crate) fn bytes(&self) -> &[u8] {
        // SAFETY: the runtime returned these bytes in one allocation and CodeObject owns it.
        unsafe { std::slice::from_raw_parts(self.pointer.cast(), self.size) }
    }
}

impl Drop for CodeObject {
    fn drop(&mut self) {
        // SAFETY: frees the kpack allocation once.
        unsafe { (self.free)(self.pointer) };
    }
}

/// Loads the code object selected by the wrapper's reserved index and the current AMD architecture.
///
/// # Safety
/// `metadata` must refer to valid HIPK metadata in the host image containing `wrapper`, kept loaded across the call.
pub(crate) unsafe fn load(
    wrapper: *const c_void,
    metadata: *const c_void,
    index: u32,
) -> Result<CodeObject, hipError_t> {
    if metadata.is_null() {
        return Err(hipErrorInvalidValue);
    }
    let filename = host_path(wrapper)?;
    let api = api(Path::new(OsStr::from_bytes(filename.to_bytes())))?;
    let architecture = CString::new(crate::imp::ctx::profile().name).map_err(|_| hipErrorInvalidValue)?;
    let arch = [architecture.as_ptr()];
    let mut output = CodeObject { pointer: null_mut(), size: 0, free: api.free };
    // SAFETY: kpack takes this loaded image's metadata, the archive index, and the requested architecture.
    let status = unsafe {
        (api.load)(
            api.cache as _,
            metadata,
            filename.as_ptr(),
            index,
            arch.as_ptr(),
            arch.len(),
            &mut output.pointer,
            &mut output.size,
        )
    };
    if status != 0 || output.pointer.is_null() || !(1..=isize::MAX as usize).contains(&output.size) {
        zlocm_entry::warn_once(&format!(
            "HIPK code object {index} in {}: kpack returned {status}",
            filename.to_string_lossy()
        ));
        return Err(hipErrorInvalidImage);
    }
    Ok(output)
}
