//! NVTX ranges for rocSPARSE's ROCTX ranges, loaded at run time: `libnvToolsExt.so.1` (NVTX 2's library) when it
//! loads, else NVTX 3's own injection protocol (`nvtx3/nvtxDetail/nvtxInit.h`, `nvtxImpl.h`): the tool library
//! named by `NVTX_INJECTION64_PATH` gets the export table of its `InitializeInjectionNvtx2` and fills the function
//! tables zlocm hands it; ranges go to the core module's `RangePushA` and `RangePop` it fills. Without either a
//! range is nothing.

use libloading::Library;
use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::OnceLock;

type PushFn = unsafe extern "C" fn(*const c_char) -> c_int;
type PopFn = unsafe extern "C" fn() -> c_int;
/// `NvtxFunctionPointer`: a slot an injection library fills with one of its functions.
type Slot = Option<unsafe extern "C" fn()>;

/// The callback ids of `RangePushA` and `RangePop` in the core module (`NvtxCallbackIdCore`).
const CBID_CORE_RANGE_PUSH_A: usize = 9;
const CBID_CORE_RANGE_POP: usize = 11;
/// `NVTX_CB_MODULE_CORE` .. `NVTX_CB_MODULE_SYNC` and the callback ids each has (`NVTX_CBID_*_SIZE`).
const MODULE_SIZES: [usize; 6] = [16, 9, 15, 7, 16, 7];

/// The function tables of the six modules: per module, `size + 1` pointers to slots, the first and last null (as
/// `nvtxGlobals_t`'s, whose extra null ends each table).
struct Tables {
    tables: Vec<Vec<*mut Slot>>,
    slots: Vec<Vec<Slot>>,
}

// SAFETY: the tables are written by the injection library during its initialization, which runs once (`API`), and
// read after it.
unsafe impl Send for Tables {}
// SAFETY: as for Send.
unsafe impl Sync for Tables {}

static TABLES: OnceLock<Box<Tables>> = OnceLock::new();

fn tables() -> &'static Tables {
    TABLES.get_or_init(|| {
        let mut t = Box::new(Tables { tables: vec![], slots: MODULE_SIZES.iter().map(|&n| vec![None; n]).collect() });
        let tables = t
            .slots
            .iter_mut()
            .map(|s| {
                let mut v: Vec<*mut Slot> = vec![std::ptr::null_mut()];
                v.extend(s.iter_mut().skip(1).map(|p| p as *mut Slot));
                v.push(std::ptr::null_mut());
                v
            })
            .collect();
        t.tables = tables;
        t
    })
}

/// `GetModuleFunctionTable` of the callbacks export table: the module's table and its size (`out_size` the
/// pointers less one), 0 for a module there is none of.
unsafe extern "C" fn module_function_table(module: c_int, out_table: *mut *mut *mut Slot, out_size: *mut u32) -> c_int {
    let Some(t) = usize::try_from(module).ok().and_then(|m| m.checked_sub(1)).and_then(|m| tables().tables.get(m))
    else {
        return 0;
    };
    // SAFETY: outputs the injection library passes, null or writable.
    unsafe {
        if !out_size.is_null() {
            out_size.write(t.len() as u32 - 1);
        }
        if !out_table.is_null() {
            out_table.write(t.as_ptr().cast_mut());
        }
    }
    1
}

unsafe extern "C" fn set_injection_version(_: u32) {}

#[repr(C)]
struct Callbacks {
    struct_size: usize,
    get_module_function_table: unsafe extern "C" fn(c_int, *mut *mut *mut Slot, *mut u32) -> c_int,
}

#[repr(C)]
struct VersionInfo {
    struct_size: usize,
    version: u32,
    reserved0: u32,
    set_injection_nvtx_version: unsafe extern "C" fn(u32),
}

static CALLBACKS: Callbacks =
    Callbacks { struct_size: size_of::<Callbacks>(), get_module_function_table: module_function_table };
static VERSION_INFO: VersionInfo = VersionInfo {
    struct_size: size_of::<VersionInfo>(),
    version: 3,
    reserved0: 0,
    set_injection_nvtx_version: set_injection_version,
};

/// `nvtxGetExportTable`: the callbacks (1) and version (3) export tables.
unsafe extern "C" fn export_table(id: u32) -> *const c_void {
    match id {
        1 => (&raw const CALLBACKS).cast(),
        3 => (&raw const VERSION_INFO).cast(),
        _ => std::ptr::null(),
    }
}

enum Api {
    /// libnvToolsExt's functions (the library kept loaded).
    Library(PushFn, PopFn),
    /// An injection library's, in the core module's slots.
    Injected,
}

static API: OnceLock<Option<Api>> = OnceLock::new();

fn load() -> Option<Api> {
    // SAFETY: NVTX's library, whose initializers have no requirements.
    if let Ok(lib) = unsafe { Library::new("libnvToolsExt.so.1") } {
        // SAFETY: NVTX 2's declarations of the two functions.
        let fns = unsafe { (lib.get::<PushFn>(b"nvtxRangePushA\0"), lib.get::<PopFn>(b"nvtxRangePop\0")) };
        if let (Ok(push), Ok(pop)) = fns {
            let api = Api::Library(*push, *pop);
            std::mem::forget(lib);
            return Some(api);
        }
    }
    let path = std::env::var_os("NVTX_INJECTION64_PATH")?;
    // SAFETY: the tool library the user named for NVTX injection.
    let lib = unsafe { Library::new(path) }.ok()?;
    type Init = unsafe extern "C" fn(unsafe extern "C" fn(u32) -> *const c_void) -> c_int;
    // SAFETY: NVTX 3's declaration of the injection's entry point.
    let init = *unsafe { lib.get::<Init>(b"InitializeInjectionNvtx2\0") }.ok()?;
    tables();
    // SAFETY: the export table outlives the process, as the injection library expects.
    let ok = unsafe { init(export_table) } != 0;
    std::mem::forget(lib);
    ok.then_some(Api::Injected)
}

/// The core module's slot `id`, as the injection library filled it.
fn core_slot(id: usize) -> Slot {
    // SAFETY: a slot of the core module's table; the injection library wrote it during `load`.
    unsafe { std::ptr::read_volatile(&tables().slots[0][id]) }
}

/// Pushes a range named `name`; whether there was an NVTX to push it to.
pub fn push(name: &str) -> bool {
    let Some(api) = API.get_or_init(load) else { return false };
    let Ok(name) = CString::new(name) else { return false };
    match api {
        // SAFETY: NVTX's function, with a C string.
        Api::Library(push, _) => unsafe { push(name.as_ptr()) },
        Api::Injected => match core_slot(CBID_CORE_RANGE_PUSH_A) {
            // SAFETY: the injection's `nvtxRangePushA`, with a C string.
            Some(f) => unsafe { std::mem::transmute::<unsafe extern "C" fn(), PushFn>(f)(name.as_ptr()) },
            None => return false,
        },
    };
    true
}

/// Pops the range `push` pushed.
pub fn pop() {
    match API.get() {
        // SAFETY: NVTX's function.
        Some(Some(Api::Library(_, pop))) => unsafe {
            pop();
        },
        Some(Some(Api::Injected)) => {
            if let Some(f) = core_slot(CBID_CORE_RANGE_POP) {
                // SAFETY: the injection's `nvtxRangePop`.
                unsafe { std::mem::transmute::<unsafe extern "C" fn(), PopFn>(f)() };
            }
        }
        _ => {}
    }
}
