//! HIP's dispatch tables as AMD's runtime keeps them (hipamd/src/hip_api_trace.cpp, hip_table_interface.cpp): every
//! export that a table holds calls through its entry (`load`), which starts at the export's body. The first call
//! through a table registers it with rocprofiler-register (`rocprofiler_register_library_api_table`, by the name
//! "hip", "hip_compiler" or "hip_tools"), which lets a profiling tool such as rocprofiler-sdk replace entries with
//! wrappers; without librocprofiler-register.so.0 nothing is registered. The tables themselves, with the layout of
//! hip_api_trace.hpp, are `hip_entry_points!`'s (`crate::HIP_DISPATCH_TABLE`, ...).

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, AtomicU8, Ordering};

/// A table entry: the address of the function the export calls.
pub type Entry = AtomicPtr<c_void>;

/// `rocprofiler_register_library_api_table`.
type RegisterTable = unsafe extern "C" fn(
    lib_name: *const c_char,
    import_func: extern "C" fn() -> u32,
    lib_version: u32,
    api_tables: *mut *mut c_void,
    api_table_length: u64,
    register_id: *mut u64,
) -> c_int;

const UNREGISTERED: u8 = 0;
const REGISTERING: u8 = 1;
const REGISTERED: u8 = 2;

/// A table's registration with rocprofiler-register, made on the first call through the table, as AMD's runtime
/// makes it when the table is first used (`GetDispatchTableImpl`).
pub struct Registration {
    state: AtomicU8,
    name: &'static CStr,
    import: extern "C" fn() -> u32,
    table: fn() -> *mut c_void,
}

impl Registration {
    pub const fn new(name: &'static CStr, import: extern "C" fn() -> u32, table: fn() -> *mut c_void) -> Self {
        Self { state: AtomicU8::new(UNREGISTERED), name, import, table }
    }

    /// Registers the table unless that has begun: a call through it while it is being registered (by the tool's
    /// initialization, or another thread) goes to the entry as it stands.
    #[cold]
    fn register(&self) {
        if self.state.compare_exchange(UNREGISTERED, REGISTERING, Ordering::Acquire, Ordering::Acquire).is_err() {
            return;
        }
        if let Some(register) = rocprofiler_register() {
            let mut tables = [(self.table)()];
            let mut id = 0u64;
            // SAFETY: rocprofiler-register's signature; the table lives as long as the library and has the layout
            // its name stands for (hip_api_trace.hpp's). Its status is not reported, as AMD's runtime does not.
            unsafe {
                register(self.name.as_ptr(), self.import, crate::HIP_ROCP_REG_VERSION, tables.as_mut_ptr(), 1, &mut id)
            };
        }
        self.state.store(REGISTERED, Ordering::Release);
    }
}

/// The function `entry` holds, its table registered first: one load of the table's state and one of the entry.
#[inline(always)]
pub fn load(entry: &Entry, table: &Registration) -> *mut c_void {
    if table.state.load(Ordering::Acquire) != REGISTERED {
        table.register();
    }
    entry.load(Ordering::Relaxed)
}

/// rocprofiler-register's registration function, from librocprofiler-register.so.0 if the loader finds it. AMD's
/// runtime links the library, so it is loaded whenever present: opened here as the loader would (global).
fn rocprofiler_register() -> Option<RegisterTable> {
    static F: OnceLock<Option<RegisterTable>> = OnceLock::new();
    *F.get_or_init(|| {
        use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
        // SAFETY: loading rocprofiler-register runs only its initializers, which call no HIP function.
        let lib = unsafe { Library::open(Some("librocprofiler-register.so.0"), RTLD_NOW | RTLD_GLOBAL) }.ok()?;
        // SAFETY: the function has rocprofiler-register.h's signature.
        let f = unsafe { lib.get::<RegisterTable>(b"rocprofiler_register_library_api_table") }.ok()?;
        let f = *f;
        // The library stays loaded, as a linked one does.
        std::mem::forget(lib);
        Some(f)
    })
}

// rocprofiler-register's markers of the library each table belongs to (ROCPROFILER_REGISTER_DEFINE_IMPORT), passed
// with the tables: each returns the version the tables are registered with. AMD's runtime does not export them.
pub extern "C" fn rocprofiler_register_import_hip() -> u32 {
    crate::HIP_ROCP_REG_VERSION
}

pub extern "C" fn rocprofiler_register_import_hip_compiler() -> u32 {
    crate::HIP_ROCP_REG_VERSION
}

pub extern "C" fn rocprofiler_register_import_hip_tools() -> u32 {
    crate::HIP_ROCP_REG_VERSION
}

/// Reports the devices' UUIDs to the tools table's `__hipReportDevices` when a tool has set it, once the driver is
/// initialized, as AMD's runtime does after creating its devices (hipamd/src/hip_context.cpp). Runs once.
pub fn report_devices(d: &zlocm_cuda::Driver) {
    static STATE: AtomicU8 = AtomicU8::new(UNREGISTERED);
    if STATE.load(Ordering::Acquire) != UNREGISTERED
        || STATE.compare_exchange(UNREGISTERED, REGISTERING, Ordering::Acquire, Ordering::Acquire).is_err()
    {
        return;
    }
    let table = &crate::HIP_TOOLS_DISPATCH_TABLE;
    let f = load(&table.__hipReportDevices_fn, &table.registration);
    if !f.is_null() {
        let mut n = 0;
        // SAFETY: writes one int.
        if unsafe { (d.cuDeviceGetCount)(&mut n) } != 0 {
            n = 0;
        }
        let mut uuids = vec![zlocm_hip_sys::hipUUID::default(); n.max(0) as usize];
        for (i, u) in uuids.iter_mut().enumerate() {
            // SAFETY: writes the 16 bytes of a UUID.
            unsafe { (d.cuDeviceGetUuid_v2)((&raw mut u.bytes).cast(), i as c_int) };
        }
        // SAFETY: the entry holds a `t___hipReportDevices`, set by the tool.
        let report: unsafe extern "C" fn(usize, *const zlocm_hip_sys::hipUUID) = unsafe { std::mem::transmute(f) };
        unsafe { report(uuids.len(), uuids.as_ptr()) };
    }
    STATE.store(REGISTERED, Ordering::Release);
}
