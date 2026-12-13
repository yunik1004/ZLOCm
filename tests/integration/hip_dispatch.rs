//! HIP's dispatch tables as rocprofiler-sdk sees them: a fake rocprofiler-register (`librocprofiler-register.so.0`,
//! built here with the host's C compiler and loaded before the first HIP call) receives the three tables on their
//! first use, with AMD's runtime's names, version and sizes, and wraps entries as rocprofiler-sdk does; the exports
//! call through the wrappers, the tools table's `__hipReportDevices` gets the devices, and an entry replaced later
//! redirects its export too. One test: the registration is the process's.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::atomic::Ordering;
use zlocm_hip_sys::*;

unsafe extern "C" {
    fn __hipPushCallConfiguration(grid: dim3, block: dim3, shared: usize, stream: hipStream_t) -> hipError_t;
    fn __hipPopCallConfiguration(
        grid: *mut dim3,
        block: *mut dim3,
        shared: *mut usize,
        stream: *mut hipStream_t,
    ) -> hipError_t;
}

/// The fake rocprofiler-register: records each registration, wraps the `hip` table's entry at `fake_wrap_offset`
/// (a `hipError_t (*)(int*)`) with a counting wrapper, and sets the `hip_tools` table's `__hipReportDevices`.
const FAKE: &str = r#"
#include <stddef.h>
#include <stdint.h>
#include <string.h>
struct record { char name[32]; uint32_t version, import_version; void* table; uint64_t count; };
struct record fake_records[8];
int fake_count;
size_t fake_wrap_offset;
long fake_wrapped_calls;
long fake_reported = -1;
static int (*original)(int*);
static int wrapper(int* n) { fake_wrapped_calls++; return original(n); }
static void report(size_t n, const void* uuids) { (void)uuids; fake_reported = (long)n; }
int rocprofiler_register_library_api_table(const char* name, uint32_t (*import)(void), uint32_t version,
                                           void** tables, uint64_t count, uint64_t* id) {
  struct record* r = &fake_records[fake_count++];
  strncpy(r->name, name, sizeof r->name - 1);
  r->version = version;
  r->import_version = import();
  r->table = tables[0];
  r->count = count;
  if (!strcmp(name, "hip") && fake_wrap_offset) {
    void** entry = (void**)((char*)tables[0] + fake_wrap_offset);
    original = (int (*)(int*))*entry;
    *entry = (void*)wrapper;
  }
  if (!strcmp(name, "hip_tools")) ((void**)tables[0])[1] = (void*)report;
  *id = (uint64_t)fake_count;
  return 0;
}
"#;

#[repr(C)]
struct Record {
    name: [c_char; 32],
    version: u32,
    import_version: u32,
    table: *mut c_void,
    count: u64,
}

/// The number of fields of `table` in zlocm-hip-sys/api-tables.txt.
fn fields(table: &str) -> usize {
    include_str!("../../crates/zlocm-hip-sys/api-tables.txt")
        .lines()
        .filter(|l| l.split(' ').next() == Some(table))
        .count()
}

fn table_address<T>(t: &T) -> usize {
    t as *const T as usize
}

unsafe extern "C" fn fake_driver_version(v: *mut c_int) -> hipError_t {
    unsafe { v.write(4242) };
    hipSuccess
}

#[test]
fn tables_registered_wrapped_and_redirected() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hip_dispatch");
    std::fs::create_dir_all(&dir).unwrap();
    let (src, lib) = (dir.join("fake.c"), dir.join("librocprofiler-register.so.0"));
    std::fs::write(&src, FAKE).unwrap();
    let cc = std::env::var("CC").unwrap_or("cc".into());
    let built = std::process::Command::new(&cc)
        .args(["-shared", "-fPIC", "-O1", "-Wl,-soname,librocprofiler-register.so.0", "-o"])
        .arg(&lib)
        .arg(&src)
        .status()
        .unwrap_or_else(|e| panic!("{cc}: {e}: this test builds a library with the host's C compiler (CC)"));
    assert!(built.success(), "{cc} failed on {}", src.display());
    use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
    // Loaded by path under its soname, before any HIP call: zlocm's `dlopen("librocprofiler-register.so.0")` finds it.
    let fake = unsafe { Library::open(Some(&lib), RTLD_NOW | RTLD_GLOBAL) }.unwrap();
    let var = |name: &str| unsafe { *fake.get::<*mut c_void>(name.as_bytes()).unwrap() };
    let records = var("fake_records") as *const Record;
    let count = || unsafe { *(var("fake_count") as *const c_int) } as usize;
    // The registration of `name`, if made.
    let registered = |name: &CStr| {
        (0..count()).map(|k| unsafe { &*records.add(k) }).find(|r| unsafe { CStr::from_ptr(r.name.as_ptr()) } == name)
    };
    let wrapped = || unsafe { *(var("fake_wrapped_calls") as *const i64) };

    // hipGetDeviceCount's entry is the one wrapped.
    let hip = &amdhip64::HIP_DISPATCH_TABLE;
    let (entry, _) = amdhip64::dispatch_entry("hipGetDeviceCount").unwrap();
    let body = entry.load(Ordering::Relaxed);
    unsafe { *(var("fake_wrap_offset") as *mut usize) = table_address(entry) - table_address(hip) };
    assert_eq!(count(), 0, "registered before the first call");

    // The first call through the table registers it, as AMD's runtime does: "hip", its version (7.2 as
    // ROCPROFILER_REGISTER_COMPUTE_VERSION_3(7, 2, 0)) from both the call and the import function, one table
    // whose size covers hip_api_trace.hpp's fields; the call already goes through the wrapper.
    let mut n = -1;
    let have_device = unsafe { hipGetDeviceCount(&mut n) } == hipSuccess && n > 0;
    let r = registered(c"hip").expect("hip registered");
    assert_eq!((r.version, r.import_version, r.count), (70200, 70200, 1));
    assert_eq!(r.table as usize, table_address(hip));
    assert_eq!(hip.size, 8 * (1 + fields("HipDispatchTable")));
    assert_eq!(wrapped(), 1, "the export calls the tool's wrapper");
    assert_ne!(entry.load(Ordering::Relaxed), body);
    let mut again = -1;
    assert_eq!(unsafe { hipGetDeviceCount(&mut again) }, unsafe { hipGetDeviceCount(&mut n) });
    assert_eq!((wrapped(), again), (3, n), "the wrapper calls the body");

    // `hipChooseDevice_fn` holds hipChooseDeviceR0600 (hip_runtime_api.h's renaming), at the field's offset.
    let (choose, _) = amdhip64::dispatch_entry("hipChooseDeviceR0600").unwrap();
    let index = include_str!("../../crates/zlocm-hip-sys/api-tables.txt")
        .lines()
        .filter(|l| l.starts_with("HipDispatchTable "))
        .position(|l| l.split(' ').nth(1) == Some("hipChooseDevice_fn"))
        .unwrap();
    assert_eq!(table_address(choose) - table_address(hip), 8 * (1 + index));

    // The compiler table registers on its first call, as "hip_compiler".
    let (g, b) = (dim3 { x: 2, y: 3, z: 4 }, dim3 { x: 5, y: 6, z: 7 });
    assert_eq!(unsafe { __hipPushCallConfiguration(g, b, 64, std::ptr::null_mut()) }, hipSuccess);
    let (mut g2, mut b2, mut s2, mut st2) = (dim3::default(), dim3::default(), 0, std::ptr::null_mut());
    assert_eq!(unsafe { __hipPopCallConfiguration(&mut g2, &mut b2, &mut s2, &mut st2) }, hipSuccess);
    assert_eq!((g2.x, g2.y, g2.z, b2.x, b2.y, b2.z, s2), (2, 3, 4, 5, 6, 7, 64));
    let c = registered(c"hip_compiler").expect("hip_compiler registered");
    assert_eq!((c.version, c.import_version, c.count), (70200, 70200, 1));
    assert_eq!(c.table as usize, table_address(&amdhip64::HIP_COMPILER_DISPATCH_TABLE));
    assert_eq!(amdhip64::HIP_COMPILER_DISPATCH_TABLE.size, 8 * (1 + fields("HipCompilerDispatchTable")));

    // With a device, the driver's initialization registers the tools table and reports the devices to the
    // `__hipReportDevices` the tool set, as AMD's runtime does once its devices exist.
    if have_device {
        assert_eq!(unsafe { hipInit(0) }, hipSuccess);
        let t = registered(c"hip_tools").expect("hip_tools registered");
        assert_eq!(t.table as usize, table_address(&amdhip64::HIP_TOOLS_DISPATCH_TABLE));
        assert_eq!(amdhip64::HIP_TOOLS_DISPATCH_TABLE.size, 8 * (1 + fields("HipToolsDispatchTable")));
        assert_eq!(unsafe { *(var("fake_reported") as *const i64) }, n as i64);
    } else {
        eprintln!("no CUDA device: device report skipped");
    }

    // An entry replaced after registration redirects its export.
    let (version, _) = amdhip64::dispatch_entry("hipDriverGetVersion").unwrap();
    let real = version.swap(fake_driver_version as *mut c_void, Ordering::Relaxed);
    let mut v = 0;
    assert_eq!(unsafe { hipDriverGetVersion(&mut v) }, hipSuccess);
    assert_eq!(v, 4242);
    version.store(real, Ordering::Relaxed);
    if have_device {
        assert_eq!(unsafe { hipDriverGetVersion(&mut v) }, hipSuccess);
        assert_ne!(v, 4242);
    }
    // Entries of functions zlocm does not export are null, as AMD's runtime leaves `hipExtHostAlloc_fn`.
    assert!(amdhip64::dispatch_entry("hipExtHostAlloc").unwrap().0.load(Ordering::Relaxed).is_null());
    if have_device {
        assert_eq!(count(), 3, "each table registered once");
    }
    // zlocm holds the fake open, as a linked rocprofiler-register stays.
    std::mem::forget(fake);
}
