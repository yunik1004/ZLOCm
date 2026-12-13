//! MIOpen's assembly convolution kernels, run as MIOpen runs them: gfx950 code objects assembled from MIOpen
//! 7.2.4's sources by ROCm 7.2.4's comgr with the options MIOpen's solutions build them with (`asm/gfx950.zst`,
//! `cargo xtask gen miopen-asm`), loaded and launched through the HIP runtime the process has (zlocm's libamdhip64,
//! which translates AMD machine code to PTX), with MIOpen's kernel arguments and launch sizes
//! (`hipExtModuleLaunchKernel` with work-item sizes and one argument buffer, as `HIPOCKernelInvoke::run`). Without a
//! HIP runtime with those functions the kernels are unavailable and the solvers run elsewhere.

use crate::entry::R;
use crate::handle::Handle;
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::{Mutex, OnceLock};
use zlocm_dnn_sys::miopenStatus_t::*;

/// The archive: one zstd frame of records sorted by file name, each the name, a NUL, the code object's size (4
/// bytes, little-endian) and the code object.
static ARCHIVE: &[u8] = include_bytes!("../../asm/gfx950.zst");

/// Every code object of the archive by the source file it was assembled from (MIOpen's `kernel_file`), sorted.
pub fn objects() -> &'static [(String, Vec<u8>)] {
    static OBJECTS: OnceLock<Vec<(String, Vec<u8>)>> = OnceLock::new();
    OBJECTS.get_or_init(|| {
        let bytes = zstd::decode_all(ARCHIVE).expect("asm/gfx950.zst is a zstd frame");
        let mut v = Vec::new();
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            let nul = rest.iter().position(|&b| b == 0).expect("a NUL after the name");
            let name = String::from_utf8(rest[..nul].to_vec()).expect("a UTF-8 name");
            let size = u32::from_le_bytes(rest[nul + 1..nul + 5].try_into().unwrap()) as usize;
            v.push((name, rest[nul + 5..nul + 5 + size].to_vec()));
            rest = &rest[nul + 5 + size..];
        }
        v
    })
}

/// The code object assembled from `file`.
pub fn object(file: &str) -> Option<&'static [u8]> {
    let v = objects();
    v.binary_search_by(|(n, _)| n.as_str().cmp(file)).ok().map(|i| &v[i].1[..])
}

type ModuleLoadData = unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> c_int;
type ModuleGetFunction = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *const std::ffi::c_char) -> c_int;
type ExtModuleLaunchKernel = unsafe extern "C" fn(
    *mut c_void,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    usize,
    *mut c_void,
    *mut *mut c_void,
    *mut *mut c_void,
    *mut c_void,
    *mut c_void,
    u32,
) -> c_int;
type GetDevice = unsafe extern "C" fn(*mut c_int) -> c_int;
type SetDevice = unsafe extern "C" fn(c_int) -> c_int;

/// The HIP runtime functions the kernels are run with.
struct Hip {
    load: ModuleLoadData,
    function: ModuleGetFunction,
    launch: ExtModuleLaunchKernel,
    get_device: GetDevice,
    set_device: SetDevice,
}

/// The address of the HIP runtime's function `name` (NUL-terminated): in the libamdhip64 the process has loaded, else
/// among the process's global symbols (where a program linking the HIP runtime statically has it).
fn hip_symbol(name: &[u8]) -> Option<usize> {
    use libloading::os::unix::{Library, RTLD_LAZY};
    const RTLD_NOLOAD: c_int = 4;
    // SAFETY: opens a library the process has loaded (running no initializer), or the process itself; only an
    // address is taken, and neither is closed while it may be called (the handles are leaked).
    let find = |lib: Library| unsafe {
        let f = lib.get::<*mut c_void>(name).ok().map(|f| *f as usize);
        std::mem::forget(lib);
        f.filter(|&f| f != 0)
    };
    // SAFETY: as above.
    let loaded = unsafe { Library::open(Some("libamdhip64.so.7"), RTLD_LAZY | RTLD_NOLOAD) };
    loaded.ok().and_then(find).or_else(|| find(Library::this()))
}

fn hip() -> Option<&'static Hip> {
    static HIP: OnceLock<Option<Hip>> = OnceLock::new();
    HIP.get_or_init(|| {
        // SAFETY: each address is the HIP runtime's function of that name, of the signature hip_runtime_api.h and
        // hip_ext.h declare.
        unsafe {
            Some(Hip {
                load: std::mem::transmute::<usize, ModuleLoadData>(hip_symbol(b"hipModuleLoadData\0")?),
                function: std::mem::transmute::<usize, ModuleGetFunction>(hip_symbol(b"hipModuleGetFunction\0")?),
                launch: std::mem::transmute::<usize, ExtModuleLaunchKernel>(hip_symbol(b"hipExtModuleLaunchKernel\0")?),
                get_device: std::mem::transmute::<usize, GetDevice>(hip_symbol(b"hipGetDevice\0")?),
                set_device: std::mem::transmute::<usize, SetDevice>(hip_symbol(b"hipSetDevice\0")?),
            })
        }
    })
    .as_ref()
}

/// Whether the kernels can run: the process has a HIP runtime.
pub fn available() -> bool {
    hip().is_some()
}

/// Kernel `name` of the code object assembled from `file`: its HIP function, the module loaded once per process
/// (the runtime loads it on each device at first use there).
fn function(file: &str, name: &str) -> R<usize> {
    static FUNCTIONS: Mutex<Option<HashMap<(String, String), usize>>> = Mutex::new(None);
    let hip = hip().ok_or(miopenStatusNotImplemented)?;
    let mut map = FUNCTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let map = map.get_or_insert_with(HashMap::new);
    if let Some(&f) = map.get(&(file.to_string(), name.to_string())) {
        return Ok(f);
    }
    let co = object(file).ok_or(miopenStatusInternalError)?;
    let mut module = std::ptr::null_mut();
    // SAFETY: a code object that lives as long as the process (the runtime keeps a copy).
    if unsafe { (hip.load)(&mut module, co.as_ptr().cast()) } != 0 {
        return Err(miopenStatusInternalError);
    }
    let cname = std::ffi::CString::new(name).map_err(|_| miopenStatusInternalError)?;
    let mut f = std::ptr::null_mut();
    // SAFETY: a module just loaded and a NUL-terminated name; the module is never unloaded.
    if unsafe { (hip.function)(&mut f, module, cname.as_ptr()) } != 0 {
        return Err(miopenStatusInternalError);
    }
    map.insert((file.to_string(), name.to_string()), f as usize);
    Ok(f as usize)
}

/// A kernel's explicit arguments laid out as MIOpen lays them (`KernelArgsPack`, `OpKernelArg`): each at the next
/// multiple of its size.
#[derive(Default, Clone, Debug)]
pub struct Args(pub Vec<u8>);

impl Args {
    fn put(&mut self, bytes: &[u8]) -> &mut Self {
        let a = bytes.len();
        self.0.resize(self.0.len().div_ceil(a) * a, 0);
        self.0.extend_from_slice(bytes);
        self
    }
    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.put(&v.to_le_bytes())
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.put(&v.to_le_bytes())
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.put(&v.to_le_bytes())
    }
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.put(&[v])
    }
}

/// A kernel launch: the code object's source file, the kernel, the global and local sizes in work-items (MIOpen's
/// `g_wk` and `l_wk`), and the arguments.
#[derive(Clone, Debug)]
pub struct Launch {
    pub file: String,
    pub name: String,
    pub global: [u32; 3],
    pub local: [u32; 3],
    pub args: Args,
}

/// Launches made so far.
static LAUNCHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The launches `launch` has made in the process.
pub fn launches() -> u64 {
    LAUNCHES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Runs `l` on the handle's stream and device (HIP's current device switched to it for the launch).
pub fn launch(h: &mut Handle, l: &Launch) -> R {
    let hip = hip().ok_or(miopenStatusNotImplemented)?;
    let f = function(&l.file, &l.name)?;
    let device = h.device()?;
    let mut previous = 0;
    // SAFETY: writes the thread's device.
    if unsafe { (hip.get_device)(&mut previous) } != 0 {
        return Err(miopenStatusInternalError);
    }
    // SAFETY: a device ordinal of the process's.
    if previous != device && unsafe { (hip.set_device)(device) } != 0 {
        return Err(miopenStatusInternalError);
    }
    let mut size = l.args.0.len();
    let mut extra: [*mut c_void; 5] = [
        std::ptr::without_provenance_mut(1),
        l.args.0.as_ptr() as *mut c_void,
        std::ptr::without_provenance_mut(2),
        (&mut size as *mut usize).cast(),
        std::ptr::without_provenance_mut(3),
    ];
    let [gx, gy, gz] = l.global;
    let [lx, ly, lz] = l.local;
    // SAFETY: a function of a loaded module; `extra` lists the argument buffer and its size
    // (HIP_LAUNCH_PARAM_BUFFER_POINTER, _SIZE, _END), both alive for the call, which copies them.
    let r = unsafe {
        (hip.launch)(
            f as *mut c_void,
            gx,
            gy,
            gz,
            lx,
            ly,
            lz,
            0,
            h.stream.cast(),
            std::ptr::null_mut(),
            extra.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if previous != device {
        // SAFETY: the thread's device before.
        unsafe { (hip.set_device)(previous) };
    }
    if r != 0 {
        if zlocm_entry::tracing() {
            eprintln!("zlocm: MIOpen: launching {} failed with HIP error {r}", l.name);
        }
        return Err(miopenStatusInternalError);
    }
    LAUNCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}
