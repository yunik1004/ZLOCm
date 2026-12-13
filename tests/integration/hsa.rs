//! libhsa-runtime64 through its C functions, with zlocm's HIP runtime linked in (zlocm-hsa finds its functions among
//! the process's symbols): the runtime's reference count and system information, the agents, pools, caches and ISAs
//! rocminfo prints, signals and their waits, memory (pools, copies, fills, asynchronous copies after dependencies,
//! locking, pointer information), executables of a gfx950 code object (`data/gfx950/basic.co`) and their symbols, and
//! AQL queues running kernel dispatch, barrier-AND / barrier-OR and barrier-value packets on the GPU. Each test
//! holds the runtime open for its duration; without a CUDA device the tests that need one return early.

#![allow(non_upper_case_globals)]

use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use zlocm_hsa as h;
use zlocm_hsa_sys::*;

/// Serializes the tests: the reference count test closes the runtime.
static LOCK: Mutex<()> = Mutex::new(());

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let s = unsafe { $e };
        assert_eq!(s, HSA_STATUS_SUCCESS, "{}", stringify!($e))
    }};
}

/// The runtime open (closed when dropped), with the agents it found.
struct Open {
    _lock: MutexGuard<'static, ()>,
    cpu: hsa_agent_t,
    gpus: Vec<hsa_agent_t>,
}

impl Drop for Open {
    fn drop(&mut self) {
        ok!(h::hsa_shut_down());
    }
}

unsafe extern "C" fn collect(agent: hsa_agent_t, data: *mut c_void) -> hsa_status_t {
    unsafe { (*data.cast::<Vec<hsa_agent_t>>()).push(agent) };
    HSA_STATUS_SUCCESS
}

fn agents() -> Vec<hsa_agent_t> {
    let mut v: Vec<hsa_agent_t> = Vec::new();
    ok!(h::hsa_iterate_agents(Some(collect), (&raw mut v).cast()));
    v
}

fn device_type(a: hsa_agent_t) -> u32 {
    let mut t = 0u32;
    ok!(h::hsa_agent_get_info(a, HSA_AGENT_INFO_DEVICE, (&raw mut t).cast()));
    t
}

/// Keeps zlocm's HIP functions zlocm-hsa calls in the test program, where `--export-dynamic` exports them and
/// zlocm-hsa finds them (else it would load the system's libamdhip64).
fn link_hip() {
    use amdhip64::*;
    std::hint::black_box([
        hipDeviceCanAccessPeer as *const (),
        hipDeviceEnablePeerAccess as *const (),
        hipDeviceGetAttribute as *const (),
        hipDeviceGetStreamPriorityRange as *const (),
        hipDeviceGetUuid as *const (),
        hipEventCreateWithFlags as *const (),
        hipEventDestroy as *const (),
        hipEventElapsedTime as *const (),
        hipExtMallocWithFlags as *const (),
        hipExtModuleLaunchKernel as *const (),
        hipFree as *const (),
        hipGetDevice as *const (),
        hipGetDeviceCount as *const (),
        hipGetDevicePropertiesR0600 as *const (),
        hipHostFree as *const (),
        hipHostGetDevicePointer as *const (),
        hipHostMalloc as *const (),
        hipHostRegister as *const (),
        hipHostUnregister as *const (),
        hipIpcCloseMemHandle as *const (),
        hipIpcGetMemHandle as *const (),
        hipIpcOpenMemHandle as *const (),
        hipMalloc as *const (),
        hipMemAddressFree as *const (),
        hipMemAddressReserve as *const (),
        hipMemAdvise as *const (),
        hipMemcpy as *const (),
        hipMemcpyAsync as *const (),
        hipMemCreate as *const (),
        hipMemExportToShareableHandle as *const (),
        hipMemGetAccess as *const (),
        hipMemGetAddressRange as *const (),
        hipMemGetAllocationGranularity as *const (),
        hipMemGetInfo as *const (),
        hipMemImportFromShareableHandle as *const (),
        hipMemMap as *const (),
        hipMemPrefetchAsync as *const (),
        hipMemRelease as *const (),
        hipMemRetainAllocationHandle as *const (),
        hipMemSetAccess as *const (),
        hipMemsetD32 as *const (),
        hipMemUnmap as *const (),
        hipModuleGetFunction as *const (),
        hipModuleGetGlobal as *const (),
        hipModuleLoadData as *const (),
        hipModuleUnload as *const (),
        hipPointerGetAttributes as *const (),
        hipSetDevice as *const (),
        hipStreamCreateWithFlags as *const (),
        hipStreamCreateWithPriority as *const (),
        hipStreamDestroy as *const (),
        hipStreamSynchronize as *const (),
    ]);
}

/// Opens the runtime; `None` (the test skipped) without a GPU when `gpu`.
fn open(gpu: bool) -> Option<Open> {
    let lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    link_hip();
    ok!(h::hsa_init());
    let all = agents();
    let cpu = all[0];
    let gpus: Vec<_> = all.iter().copied().filter(|a| device_type(*a) == HSA_DEVICE_TYPE_GPU).collect();
    let o = Open { _lock: lock, cpu, gpus };
    if gpu && o.gpus.is_empty() {
        eprintln!("no GPU: skipped");
        return None;
    }
    Some(o)
}

fn name(a: hsa_agent_t, attribute: u32) -> String {
    let mut b = [0u8; 64];
    ok!(h::hsa_agent_get_info(a, attribute, b.as_mut_ptr().cast()));
    CStr::from_bytes_until_nul(&b).unwrap().to_string_lossy().into_owned()
}

fn u32_info(a: hsa_agent_t, attribute: u32) -> u32 {
    let mut v = 0u32;
    ok!(h::hsa_agent_get_info(a, attribute, (&raw mut v).cast()));
    v
}

unsafe extern "C" fn collect_pool(p: hsa_amd_memory_pool_t, data: *mut c_void) -> hsa_status_t {
    unsafe { (*data.cast::<Vec<hsa_amd_memory_pool_t>>()).push(p) };
    HSA_STATUS_SUCCESS
}

fn pools(a: hsa_agent_t) -> Vec<hsa_amd_memory_pool_t> {
    let mut v: Vec<hsa_amd_memory_pool_t> = Vec::new();
    ok!(h::hsa_amd_agent_iterate_memory_pools(a, Some(collect_pool), (&raw mut v).cast()));
    v
}

fn pool_u32(p: hsa_amd_memory_pool_t, attribute: u32) -> u32 {
    let mut v = 0u32;
    ok!(h::hsa_amd_memory_pool_get_info(p, attribute, (&raw mut v).cast()));
    v
}

/// The first global pool of an agent whose flags have `flag`.
fn pool_with(a: hsa_agent_t, flag: u32) -> hsa_amd_memory_pool_t {
    *pools(a)
        .iter()
        .find(|p| {
            pool_u32(**p, HSA_AMD_MEMORY_POOL_INFO_SEGMENT) == HSA_AMD_SEGMENT_GLOBAL
                && pool_u32(**p, HSA_AMD_MEMORY_POOL_INFO_GLOBAL_FLAGS) & flag != 0
        })
        .expect("a pool with the flag")
}

fn alloc<T>(p: hsa_amd_memory_pool_t, n: usize) -> *mut T {
    let mut x: *mut c_void = null_mut();
    ok!(h::hsa_amd_memory_pool_allocate(p, n * size_of::<T>(), 0, &mut x));
    x.cast()
}

fn signal(v: i64) -> hsa_signal_t {
    let mut s = hsa_signal_t { handle: 0 };
    ok!(h::hsa_signal_create(v, 0, null(), &mut s));
    s
}

fn freq() -> u64 {
    let mut f = 0u64;
    ok!(h::hsa_system_get_info(HSA_SYSTEM_INFO_TIMESTAMP_FREQUENCY, (&raw mut f).cast()));
    f
}

#[test]
fn reference_count() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    link_hip();
    // Closed: every call but hsa_init answers not initialized.
    assert_eq!(unsafe { h::hsa_shut_down() }, HSA_STATUS_ERROR_NOT_INITIALIZED);
    let mut v = 0u16;
    assert_eq!(
        unsafe { h::hsa_system_get_info(HSA_SYSTEM_INFO_VERSION_MAJOR, (&raw mut v).cast()) },
        HSA_STATUS_ERROR_NOT_INITIALIZED
    );
    ok!(h::hsa_init());
    ok!(h::hsa_init());
    ok!(h::hsa_shut_down());
    ok!(h::hsa_system_get_info(HSA_SYSTEM_INFO_VERSION_MAJOR, (&raw mut v).cast()));
    assert_eq!(v, 1);
    ok!(h::hsa_shut_down());
    assert_eq!(unsafe { h::hsa_shut_down() }, HSA_STATUS_ERROR_NOT_INITIALIZED);
}

#[test]
fn system_info() {
    let _o = open(false);
    let (mut major, mut minor) = (0u16, 0u16);
    ok!(h::hsa_system_get_info(HSA_SYSTEM_INFO_VERSION_MAJOR, (&raw mut major).cast()));
    ok!(h::hsa_system_get_info(HSA_SYSTEM_INFO_VERSION_MINOR, (&raw mut minor).cast()));
    assert_eq!((major, minor), (1, 1));
    // The system clock is CLOCK_BOOTTIME in nanoseconds, as ROCr's.
    let mut t0 = 0u64;
    ok!(h::hsa_system_get_info(HSA_SYSTEM_INFO_TIMESTAMP, (&raw mut t0).cast()));
    let mut ts = std::mem::MaybeUninit::<[i64; 2]>::uninit();
    unsafe extern "C" {
        fn clock_gettime(clock: i32, ts: *mut [i64; 2]) -> i32;
    }
    unsafe { clock_gettime(7, ts.as_mut_ptr()) };
    let now = unsafe { ts.assume_init() };
    let boot = (now[0] * 1_000_000_000 + now[1]) as u64;
    assert!(boot >= t0 && boot - t0 < 1_000_000_000, "{t0} vs {boot}");
    assert_eq!(freq(), 1_000_000_000);
    let mut model = 0u32;
    ok!(h::hsa_system_get_info(HSA_SYSTEM_INFO_MACHINE_MODEL, (&raw mut model).cast()));
    assert_eq!(model, HSA_MACHINE_MODEL_LARGE);
    let mut s: *const c_char = null();
    ok!(h::hsa_status_string(HSA_STATUS_ERROR_INVALID_AGENT, &mut s));
    assert!(unsafe { CStr::from_ptr(s) }.to_str().unwrap().starts_with("HSA_STATUS_ERROR_INVALID_AGENT"));
    let mut supported = false;
    ok!(h::hsa_system_extension_supported(HSA_EXTENSION_AMD_LOADER as u16, 1, 0, &mut supported));
    assert!(supported);
    // The finalizer is not there, as in ROCr 7.
    let mut table = [0u8; 64];
    assert_eq!(
        unsafe {
            h::hsa_system_get_major_extension_table(HSA_EXTENSION_FINALIZER as u16, 1, 64, table.as_mut_ptr().cast())
        },
        HSA_STATUS_ERROR
    );
}

#[test]
fn agents_pools_caches_isas() {
    let Some(o) = open(true) else { return };
    assert_eq!(device_type(o.cpu), HSA_DEVICE_TYPE_CPU);
    assert_eq!(name(o.cpu, HSA_AGENT_INFO_VENDOR_NAME), "CPU");
    let g = o.gpus[0];
    assert_eq!(name(g, HSA_AGENT_INFO_VENDOR_NAME), "AMD");
    let gfx = name(g, HSA_AGENT_INFO_NAME);
    assert!(gfx.starts_with("gfx"), "{gfx}");
    assert_eq!(u32_info(g, HSA_AGENT_INFO_FEATURE), HSA_AGENT_FEATURE_KERNEL_DISPATCH);
    assert_eq!(u32_info(g, HSA_AGENT_INFO_QUEUE_MAX_SIZE), 0x20000);
    assert_eq!(u32_info(g, HSA_AGENT_INFO_NODE), 1);
    assert!(u32_info(g, HSA_AMD_AGENT_INFO_COMPUTE_UNIT_COUNT) > 0);
    let mut uuid = [0u8; 32];
    ok!(h::hsa_agent_get_info(g, HSA_AMD_AGENT_INFO_UUID, uuid.as_mut_ptr().cast()));
    assert!(uuid.starts_with(b"GPU-"));
    // The CPU's pools: fine, extended fine, kernarg, coarse; the GPU's: coarse, extended fine, group.
    let flags: Vec<u32> = pools(o.cpu).iter().map(|p| pool_u32(*p, HSA_AMD_MEMORY_POOL_INFO_GLOBAL_FLAGS)).collect();
    assert_eq!(
        flags,
        [
            HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED,
            HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_EXTENDED_SCOPE_FINE_GRAINED,
            HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED | HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT,
            HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED,
        ]
    );
    let gp = pools(g);
    assert_eq!(gp.len(), 3);
    assert_eq!(pool_u32(gp[2], HSA_AMD_MEMORY_POOL_INFO_SEGMENT), HSA_AMD_SEGMENT_GROUP);
    // Access: own pools by default, the system's from a GPU disallowed by default, VRAM from the CPU too.
    let access = |a: hsa_agent_t, p: hsa_amd_memory_pool_t| {
        let mut v = 0u32;
        ok!(h::hsa_amd_agent_memory_pool_get_info(a, p, HSA_AMD_AGENT_MEMORY_POOL_INFO_ACCESS, (&raw mut v).cast()));
        v
    };
    assert_eq!(access(g, gp[0]), HSA_AMD_MEMORY_POOL_ACCESS_ALLOWED_BY_DEFAULT);
    assert_eq!(access(g, pools(o.cpu)[0]), HSA_AMD_MEMORY_POOL_ACCESS_DISALLOWED_BY_DEFAULT);
    assert_eq!(access(o.cpu, gp[0]), HSA_AMD_MEMORY_POOL_ACCESS_DISALLOWED_BY_DEFAULT);
    // Regions: a GPU's own and the system's.
    unsafe extern "C" fn count(_: hsa_region_t, data: *mut c_void) -> hsa_status_t {
        unsafe { *data.cast::<u32>() += 1 };
        HSA_STATUS_SUCCESS
    }
    let mut n = 0u32;
    ok!(h::hsa_agent_iterate_regions(g, Some(count), (&raw mut n).cast()));
    assert_eq!(n, 7);
    // Caches: the GPU's L2, named after it.
    unsafe extern "C" fn cache(c: hsa_cache_t, data: *mut c_void) -> hsa_status_t {
        let mut level = 0u8;
        let mut size = 0u32;
        let mut name: *const c_char = null();
        unsafe {
            assert_eq!(h::hsa_cache_get_info(c, HSA_CACHE_INFO_LEVEL, (&raw mut level).cast()), HSA_STATUS_SUCCESS);
            assert_eq!(h::hsa_cache_get_info(c, HSA_CACHE_INFO_SIZE, (&raw mut size).cast()), HSA_STATUS_SUCCESS);
            assert_eq!(h::hsa_cache_get_info(c, HSA_CACHE_INFO_NAME, (&raw mut name).cast()), HSA_STATUS_SUCCESS);
            *data.cast::<Vec<(u8, u32, String)>>() = vec![(level, size, CStr::from_ptr(name).to_string_lossy().into())];
        }
        HSA_STATUS_SUCCESS
    }
    let mut caches: Vec<(u8, u32, String)> = Vec::new();
    ok!(h::hsa_agent_iterate_caches(g, Some(cache), (&raw mut caches).cast()));
    assert_eq!(caches[0].0, 2);
    assert!(caches[0].1 > 0 && caches[0].2 == format!("{gfx} L2"), "{caches:?}");
    // The ISA: the agent's, by name too, compatible with itself.
    let mut isa = hsa_isa_t { handle: 0 };
    ok!(h::hsa_agent_get_info(g, HSA_AGENT_INFO_ISA, (&raw mut isa).cast()));
    let mut len = 0u32;
    ok!(h::hsa_isa_get_info_alt(isa, HSA_ISA_INFO_NAME_LENGTH, (&raw mut len).cast()));
    let mut buf = vec![0u8; len as usize];
    ok!(h::hsa_isa_get_info_alt(isa, HSA_ISA_INFO_NAME, buf.as_mut_ptr().cast()));
    let isa_name = CStr::from_bytes_until_nul(&buf).unwrap().to_str().unwrap().to_string();
    assert!(isa_name.starts_with(&format!("amdgcn-amd-amdhsa--{gfx}")), "{isa_name}");
    let mut by_name = hsa_isa_t { handle: 0 };
    let c = std::ffi::CString::new("amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-").unwrap();
    ok!(h::hsa_isa_from_name(c.as_ptr(), &mut by_name));
    let mut compatible = false;
    ok!(h::hsa_isa_compatible(by_name, by_name, &mut compatible));
    assert!(compatible);
    let c = std::ffi::CString::new("amdgcn-amd-amdhsa--gfx9-4-generic").unwrap();
    let mut generic = hsa_isa_t { handle: 0 };
    ok!(h::hsa_isa_from_name(c.as_ptr(), &mut generic));
    assert_eq!(
        unsafe { h::hsa_isa_from_name(c"amdgcn-amd-amdhsa--gfx9999".as_ptr(), &mut generic) },
        HSA_STATUS_ERROR_INVALID_ISA_NAME
    );
    assert_eq!(
        unsafe { h::hsa_agent_get_info(hsa_agent_t { handle: 64 }, HSA_AGENT_INFO_NAME, buf.as_mut_ptr().cast()) },
        HSA_STATUS_ERROR_INVALID_AGENT
    );
}

#[test]
fn signals() {
    let Some(_o) = open(false) else { return };
    let s = signal(5);
    assert_eq!(unsafe { h::hsa_signal_load_relaxed(s) }, 5);
    unsafe { h::hsa_signal_add_screlease(s, 3) };
    unsafe { h::hsa_signal_subtract_relaxed(s, 1) };
    assert_eq!(unsafe { h::hsa_signal_cas_scacq_screl(s, 7, 10) }, 7);
    assert_eq!(unsafe { h::hsa_signal_exchange_relaxed(s, 2) }, 10);
    unsafe { h::hsa_signal_or_relaxed(s, 4) };
    assert_eq!(unsafe { h::hsa_signal_load_scacquire(s) }, 6);
    // A wait that times out returns the current value, after about the timeout.
    let start = std::time::Instant::now();
    let v = unsafe { h::hsa_signal_wait_scacquire(s, HSA_SIGNAL_CONDITION_EQ, 0, freq() / 50, HSA_WAIT_STATE_BLOCKED) };
    assert_eq!(v, 6);
    assert!(start.elapsed() >= std::time::Duration::from_millis(15));
    // A wait another thread satisfies.
    let h = s.handle;
    let t = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(20));
        unsafe { h::hsa_signal_store_screlease(hsa_signal_t { handle: h }, 0) };
    });
    let v = unsafe { h::hsa_signal_wait_scacquire(s, HSA_SIGNAL_CONDITION_LT, 1, u64::MAX, HSA_WAIT_STATE_BLOCKED) };
    assert_eq!(v, 0);
    t.join().unwrap();
    // Wait any / all, skipping null signals.
    let mut sigs = [signal(1), hsa_signal_t { handle: 0 }, signal(0)];
    let mut conds = [HSA_SIGNAL_CONDITION_EQ; 3];
    let mut values = [0i64; 3];
    let mut got = 0i64;
    let i = unsafe {
        h::hsa_amd_signal_wait_any(
            3,
            sigs.as_mut_ptr(),
            conds.as_mut_ptr(),
            values.as_mut_ptr(),
            u64::MAX,
            HSA_WAIT_STATE_ACTIVE,
            &mut got,
        )
    };
    assert_eq!(i, 2);
    let mut out = [9i64; 3];
    let i = unsafe {
        h::hsa_amd_signal_wait_all(
            3,
            sigs.as_mut_ptr(),
            conds.as_mut_ptr(),
            values.as_mut_ptr(),
            freq() / 100,
            HSA_WAIT_STATE_BLOCKED,
            out.as_mut_ptr(),
        )
    };
    assert_eq!(i, u32::MAX, "one signal stays 1");
    unsafe { h::hsa_signal_store_relaxed(sigs[0], 0) };
    let i = unsafe {
        h::hsa_amd_signal_wait_all(
            3,
            sigs.as_mut_ptr(),
            conds.as_mut_ptr(),
            values.as_mut_ptr(),
            u64::MAX,
            HSA_WAIT_STATE_BLOCKED,
            out.as_mut_ptr(),
        )
    };
    assert_eq!((i, out), (0, [0, 0, 0]));
    // An asynchronous handler runs once its condition holds, with the value.
    static SEEN: AtomicU32 = AtomicU32::new(0);
    unsafe extern "C" fn handler(value: i64, arg: *mut c_void) -> bool {
        SEEN.store(value as u32 + arg as u32, Ordering::Release);
        false
    }
    let a = signal(0);
    ok!(h::hsa_amd_signal_async_handler(a, HSA_SIGNAL_CONDITION_GTE, 40, Some(handler), 2 as *mut c_void));
    unsafe { h::hsa_signal_store_screlease(a, 40) };
    let start = std::time::Instant::now();
    while SEEN.load(Ordering::Acquire) == 0 && start.elapsed().as_secs() < 5 {
        std::thread::yield_now();
    }
    assert_eq!(SEEN.load(Ordering::Acquire), 42);
    // Value pointer: the same memory.
    let mut p: *mut i64 = null_mut();
    ok!(h::hsa_amd_signal_value_pointer(a, &mut p));
    assert_eq!(unsafe { *p }, 40);
    for x in [s, a, sigs[0], sigs[2]] {
        ok!(h::hsa_signal_destroy(x));
    }
    assert_eq!(unsafe { h::hsa_signal_destroy(s) }, HSA_STATUS_ERROR_INVALID_SIGNAL);
}

#[test]
fn memory() {
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let vram = pool_with(g, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED);
    const N: usize = 4096;
    let host: *mut u32 = alloc(system, N);
    let dev: *mut u32 = alloc(vram, N);
    let back: *mut u32 = alloc(system, N);
    let h = unsafe { std::slice::from_raw_parts_mut(host, N) };
    let b = unsafe { std::slice::from_raw_parts_mut(back, N) };
    for (i, x) in h.iter_mut().enumerate() {
        *x = i as u32 * 3;
    }
    ok!(h::hsa_memory_copy(dev.cast(), host.cast(), N * 4));
    ok!(h::hsa_memory_copy(back.cast(), dev.cast(), N * 4));
    assert_eq!(h, b);
    // A fill of device memory, then an asynchronous copy that waits for its dependency.
    ok!(h::hsa_amd_memory_fill(dev.cast(), 0xabcd, N));
    let (dep, done) = (signal(1), signal(1));
    let mut deps = [dep];
    ok!(h::hsa_amd_memory_async_copy(back.cast(), o.cpu, dev.cast(), g, N * 4, 1, deps.as_mut_ptr(), done));
    assert_eq!(
        unsafe { h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, freq() / 20, HSA_WAIT_STATE_BLOCKED) },
        1
    );
    assert_eq!(b[0], 0);
    unsafe { h::hsa_signal_store_screlease(dep, 0) };
    assert_eq!(
        unsafe { h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, u64::MAX, HSA_WAIT_STATE_BLOCKED) },
        0
    );
    assert!(b.iter().all(|&x| x == 0xabcd));
    // Pointer information of a VRAM allocation, inside it.
    let mut info = hsa_amd_pointer_info_t { size: size_of::<hsa_amd_pointer_info_t>() as u32, ..Default::default() };
    ok!(h::hsa_amd_pointer_info(dev.wrapping_add(10).cast(), &mut info, None, null_mut(), null_mut()));
    assert_eq!(info.type_, HSA_EXT_POINTER_TYPE_HSA);
    assert_eq!(info.agentBaseAddress, dev.cast());
    assert_eq!(info.sizeInBytes, N * 4);
    assert_eq!(info.agentOwner.handle, g.handle);
    ok!(h::hsa_amd_pointer_info_set_userdata(dev.cast(), 7 as *mut c_void));
    ok!(h::hsa_amd_pointer_info(dev.cast(), &mut info, None, null_mut(), null_mut()));
    assert_eq!(info.userData as usize, 7);
    // Locked host memory: its device address reaches it.
    let mut plain = vec![5u32; N];
    let mut agent_ptr: *mut c_void = null_mut();
    ok!(h::hsa_amd_memory_lock(plain.as_mut_ptr().cast(), N * 4, null_mut(), 0, &mut agent_ptr));
    ok!(h::hsa_memory_copy(dev.cast(), agent_ptr, N * 4));
    ok!(h::hsa_amd_pointer_info(plain.as_ptr().cast(), &mut info, None, null_mut(), null_mut()));
    assert_eq!(info.type_, HSA_EXT_POINTER_TYPE_LOCKED);
    ok!(h::hsa_amd_memory_unlock(plain.as_mut_ptr().cast()));
    ok!(h::hsa_memory_copy(back.cast(), dev.cast(), N * 4));
    assert!(b.iter().all(|&x| x == 5));
    // Deallocation callbacks run when the memory is freed.
    static FREED: AtomicU32 = AtomicU32::new(0);
    unsafe extern "C" fn freed(_: *mut c_void, data: *mut c_void) {
        FREED.store(data as u32, Ordering::Release);
    }
    ok!(h::hsa_amd_register_deallocation_callback(dev.cast(), Some(freed), 3 as *mut c_void));
    ok!(h::hsa_amd_memory_pool_free(dev.cast()));
    assert_eq!(FREED.load(Ordering::Acquire), 3);
    assert_eq!(unsafe { h::hsa_amd_memory_pool_free(dev.cast()) }, HSA_STATUS_ERROR_INVALID_ALLOCATION);
    let mut x: *mut c_void = null_mut();
    assert_eq!(unsafe { h::hsa_amd_memory_pool_allocate(vram, 0, 0, &mut x) }, HSA_STATUS_ERROR_INVALID_ARGUMENT);
    ok!(h::hsa_amd_memory_pool_free(host.cast()));
    ok!(h::hsa_amd_memory_pool_free(back.cast()));
}

/// The executable of `data/gfx950/basic.co` loaded for an agent.
fn executable(g: hsa_agent_t) -> hsa_executable_t {
    let code = include_bytes!("../data/gfx950/basic.co");
    let mut reader = hsa_code_object_reader_t { handle: 0 };
    ok!(h::hsa_code_object_reader_create_from_memory(code.as_ptr().cast(), code.len(), &mut reader));
    let mut exe = hsa_executable_t { handle: 0 };
    ok!(h::hsa_executable_create_alt(HSA_PROFILE_FULL, HSA_DEFAULT_FLOAT_ROUNDING_MODE_DEFAULT, null(), &mut exe));
    let mut loaded = hsa_loaded_code_object_t { handle: 0 };
    ok!(h::hsa_executable_load_agent_code_object(exe, g, reader, null(), &mut loaded));
    ok!(h::hsa_executable_freeze(exe, null()));
    assert_eq!(unsafe { h::hsa_executable_freeze(exe, null()) }, HSA_STATUS_ERROR_FROZEN_EXECUTABLE);
    ok!(h::hsa_code_object_reader_destroy(reader));
    exe
}

/// A kernel's object and kernarg size.
fn kernel(exe: hsa_executable_t, g: hsa_agent_t, name: &CStr) -> (u64, u32) {
    let mut sym = hsa_executable_symbol_t { handle: 0 };
    ok!(h::hsa_executable_get_symbol_by_name(exe, name.as_ptr(), &g, &mut sym));
    let (mut object, mut kernarg) = (0u64, 0u32);
    ok!(h::hsa_executable_symbol_get_info(sym, HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT, (&raw mut object).cast()));
    ok!(h::hsa_executable_symbol_get_info(
        sym,
        HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_KERNARG_SEGMENT_SIZE,
        (&raw mut kernarg).cast()
    ));
    (object, kernarg)
}

#[test]
fn executables() {
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    let exe = executable(g);
    // Agent symbols, named as in the code object; none of the program.
    unsafe extern "C" fn names(
        _: hsa_executable_t,
        _: hsa_agent_t,
        s: hsa_executable_symbol_t,
        data: *mut c_void,
    ) -> hsa_status_t {
        let mut len = 0u32;
        let mut kind = 0u32;
        unsafe {
            h::hsa_executable_symbol_get_info(s, HSA_EXECUTABLE_SYMBOL_INFO_NAME_LENGTH, (&raw mut len).cast());
            h::hsa_executable_symbol_get_info(s, HSA_EXECUTABLE_SYMBOL_INFO_TYPE, (&raw mut kind).cast());
            let mut b = vec![0u8; len as usize];
            h::hsa_executable_symbol_get_info(s, HSA_EXECUTABLE_SYMBOL_INFO_NAME, b.as_mut_ptr().cast());
            (*data.cast::<Vec<(String, u32)>>()).push((String::from_utf8(b).unwrap(), kind));
        }
        HSA_STATUS_SUCCESS
    }
    let mut syms: Vec<(String, u32)> = Vec::new();
    ok!(h::hsa_executable_iterate_agent_symbols(exe, g, Some(names), (&raw mut syms).cast()));
    assert!(syms.contains(&("add_one.kd".into(), HSA_SYMBOL_KIND_KERNEL)), "{syms:?}");
    assert!(syms.contains(&("saxpy.kd".into(), HSA_SYMBOL_KIND_KERNEL)), "{syms:?}");
    let mut s = hsa_executable_symbol_t { handle: 0 };
    assert_eq!(
        unsafe { h::hsa_executable_get_symbol_by_name(exe, c"add_one.kd".as_ptr(), null(), &mut s) },
        HSA_STATUS_ERROR_INVALID_SYMBOL_NAME
    );
    let (object, kernarg) = kernel(exe, g, c"add_one.kd");
    assert!(kernarg >= 20, "explicit arguments and hidden ones: {kernarg}");
    // The kernel object is the descriptor: its kernarg size field.
    assert_eq!(unsafe { *((object + 8) as *const u32) }, kernarg);
    // The loader extension: the executable of a kernel object, its loaded code object's URI.
    let mut t = std::mem::MaybeUninit::<hsa_ven_amd_loader_1_03_pfn_t>::zeroed();
    ok!(h::hsa_system_get_major_extension_table(
        HSA_EXTENSION_AMD_LOADER as u16,
        1,
        size_of::<hsa_ven_amd_loader_1_03_pfn_t>(),
        t.as_mut_ptr().cast()
    ));
    let t = unsafe { t.assume_init() };
    let mut owner = hsa_executable_t { handle: 0 };
    ok!(t.hsa_ven_amd_loader_query_executable.unwrap()(object as *const c_void, &mut owner));
    assert_eq!(owner.handle, exe.handle);
    unsafe extern "C" fn uri(_: hsa_executable_t, l: hsa_loaded_code_object_t, data: *mut c_void) -> hsa_status_t {
        let f = unsafe { *data.cast::<hsa_ven_amd_loader_1_03_pfn_t>() };
        let mut len = 0u32;
        let get = f.hsa_ven_amd_loader_loaded_code_object_get_info.unwrap();
        unsafe {
            get(l, HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_URI_LENGTH, (&raw mut len).cast());
            let mut b = vec![0u8; len as usize];
            get(l, HSA_VEN_AMD_LOADER_LOADED_CODE_OBJECT_INFO_URI, b.as_mut_ptr().cast());
            assert!(String::from_utf8(b).unwrap().starts_with("memory://"));
        }
        HSA_STATUS_INFO_BREAK
    }
    let mut tt = t;
    assert_eq!(
        unsafe {
            t.hsa_ven_amd_loader_executable_iterate_loaded_code_objects.unwrap()(exe, Some(uri), (&raw mut tt).cast())
        },
        HSA_STATUS_INFO_BREAK
    );
    ok!(h::hsa_executable_destroy(exe));
    assert_eq!(unsafe { h::hsa_executable_destroy(exe) }, HSA_STATUS_ERROR_INVALID_EXECUTABLE);
}

/// `hsa_executable_create` as ROCr's: the state asked (frozen ones refuse code objects and a second freeze) and the
/// default rounding mode; `hsa_executable_create_alt` the rounding mode asked, unfrozen.
#[test]
fn executable_create_state() {
    let Some(_o) = open(false) else { return };
    let info = |exe, attribute| {
        let mut v = u32::MAX;
        ok!(h::hsa_executable_get_info(exe, attribute, (&raw mut v).cast()));
        v
    };
    let mut exe = hsa_executable_t { handle: 0 };
    ok!(h::hsa_executable_create(HSA_PROFILE_FULL, HSA_EXECUTABLE_STATE_FROZEN, null(), &mut exe));
    assert_eq!(info(exe, HSA_EXECUTABLE_INFO_STATE), HSA_EXECUTABLE_STATE_FROZEN);
    assert_eq!(info(exe, HSA_EXECUTABLE_INFO_DEFAULT_FLOAT_ROUNDING_MODE), HSA_DEFAULT_FLOAT_ROUNDING_MODE_DEFAULT);
    assert_eq!(unsafe { h::hsa_executable_freeze(exe, null()) }, HSA_STATUS_ERROR_FROZEN_EXECUTABLE);
    ok!(h::hsa_executable_destroy(exe));
    ok!(h::hsa_executable_create(HSA_PROFILE_BASE, HSA_EXECUTABLE_STATE_UNFROZEN, null(), &mut exe));
    assert_eq!(info(exe, HSA_EXECUTABLE_INFO_STATE), HSA_EXECUTABLE_STATE_UNFROZEN);
    assert_eq!(info(exe, HSA_EXECUTABLE_INFO_PROFILE), HSA_PROFILE_BASE);
    ok!(h::hsa_executable_freeze(exe, null()));
    ok!(h::hsa_executable_destroy(exe));
    ok!(h::hsa_executable_create_alt(HSA_PROFILE_FULL, HSA_DEFAULT_FLOAT_ROUNDING_MODE_ZERO, null(), &mut exe));
    assert_eq!(info(exe, HSA_EXECUTABLE_INFO_STATE), HSA_EXECUTABLE_STATE_UNFROZEN);
    assert_eq!(info(exe, HSA_EXECUTABLE_INFO_DEFAULT_FLOAT_ROUNDING_MODE), HSA_DEFAULT_FLOAT_ROUNDING_MODE_ZERO);
    ok!(h::hsa_executable_destroy(exe));
    assert_eq!(
        unsafe { h::hsa_executable_create(HSA_PROFILE_FULL, 2, null(), &mut exe) },
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { h::hsa_executable_create_alt(2, HSA_DEFAULT_FLOAT_ROUNDING_MODE_DEFAULT, null(), &mut exe) },
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    );
}

/// Writes a packet's body (all but its first 32-bit word), then publishes the header word.
fn publish<T>(q: *mut hsa_queue_t, packet: T, header: u32) -> u64 {
    unsafe {
        let index = h::hsa_queue_add_write_index_relaxed(q, 1);
        let p = ((*q).base_address as *mut T).add((index % (*q).size as u64) as usize);
        let bytes = std::slice::from_raw_parts((&raw const packet).cast::<u8>(), size_of::<T>());
        std::ptr::copy_nonoverlapping(bytes[4..].as_ptr(), p.cast::<u8>().add(4), size_of::<T>() - 4);
        (*p.cast::<std::sync::atomic::AtomicU32>()).store(header, Ordering::Release);
        h::hsa_signal_store_screlease((*q).doorbell_signal, index as i64);
        index
    }
}

fn header(ty: u32) -> u32 {
    ty << HSA_PACKET_HEADER_TYPE
        | 1 << HSA_PACKET_HEADER_BARRIER
        | HSA_FENCE_SCOPE_SYSTEM << HSA_PACKET_HEADER_ACQUIRE_FENCE_SCOPE
        | HSA_FENCE_SCOPE_SYSTEM << HSA_PACKET_HEADER_RELEASE_FENCE_SCOPE
}

#[test]
fn queues() {
    let Some(o) = open(true) else { return };
    let g = o.gpus[0];
    let exe = executable(g);
    let (object, kernarg_size) = kernel(exe, g, c"add_one.kd");
    let system = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED);
    let kernarg_pool = pool_with(o.cpu, HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT);
    const N: usize = 1000;
    let input: *mut f32 = alloc(system, N);
    let output: *mut f32 = alloc(system, N);
    for i in 0..N {
        unsafe { *input.add(i) = i as f32 * 0.5 };
    }
    let args: *mut u8 = alloc(kernarg_pool, kernarg_size as usize);
    unsafe {
        std::ptr::write_bytes(args, 0, kernarg_size as usize);
        args.cast::<*mut f32>().write(output);
        args.add(8).cast::<*const f32>().write(input);
        args.add(16).cast::<i32>().write(N as i32);
    }
    // A CPU agent has no packet processor; sizes must be powers of two.
    let mut q: *mut hsa_queue_t = null_mut();
    assert_eq!(
        unsafe { h::hsa_queue_create(o.cpu, 64, HSA_QUEUE_TYPE_MULTI, None, null_mut(), 0, 0, &mut q) },
        HSA_STATUS_ERROR
    );
    assert_eq!(
        unsafe { h::hsa_queue_create(g, 100, HSA_QUEUE_TYPE_MULTI, None, null_mut(), 0, 0, &mut q) },
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    );
    static ERRORS: AtomicU32 = AtomicU32::new(0);
    unsafe extern "C" fn on_error(status: hsa_status_t, _: *mut hsa_queue_t, _: *mut c_void) {
        ERRORS.store(status, Ordering::Release);
    }
    ok!(h::hsa_queue_create(g, 64, HSA_QUEUE_TYPE_MULTI, Some(on_error), null_mut(), u32::MAX, u32::MAX, &mut q));
    ok!(h::hsa_amd_profiling_set_profiler_enabled(q, 1));
    let done = signal(1);
    let mut p = hsa_kernel_dispatch_packet_t {
        workgroup_size_x: 128,
        workgroup_size_y: 1,
        workgroup_size_z: 1,
        grid_size_x: N as u32,
        grid_size_y: 1,
        grid_size_z: 1,
        kernel_object: object,
        kernarg_address: args.cast(),
        completion_signal: done,
        ..Default::default()
    };
    let setup = 1u32 << HSA_KERNEL_DISPATCH_PACKET_SETUP_DIMENSIONS;
    let index = publish(q, p, header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | setup << 16);
    assert_eq!(
        unsafe { h::hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq(), HSA_WAIT_STATE_BLOCKED) },
        0
    );
    for i in 0..N {
        assert_eq!(unsafe { *output.add(i) }, i as f32 * 0.5 + 1.0, "{i}");
    }
    let mut time = hsa_amd_profiling_dispatch_time_t::default();
    ok!(h::hsa_amd_profiling_get_dispatch_time(g, done, &mut time));
    assert!(time.start > 0 && time.end >= time.start, "{time:?}");
    // The packet was consumed: invalid header, read index past it.
    let start = std::time::Instant::now();
    while unsafe { h::hsa_queue_load_read_index_scacquire(q) } <= index && start.elapsed().as_secs() < 5 {
        std::thread::yield_now();
    }
    assert_eq!(unsafe { h::hsa_queue_load_read_index_scacquire(q) }, index + 1);
    // Barrier-OR: waits for any of its dependencies; barrier-AND for all.
    let (a, b, or_done, and_done) = (signal(1), signal(1), signal(1), signal(1));
    let mut bp = hsa_barrier_or_packet_t { completion_signal: or_done, ..Default::default() };
    bp.dep_signal[0] = a;
    bp.dep_signal[3] = b;
    publish(q, bp, header(HSA_PACKET_TYPE_BARRIER_OR));
    let mut ap = hsa_barrier_and_packet_t { completion_signal: and_done, ..Default::default() };
    ap.dep_signal[0] = a;
    ap.dep_signal[1] = b;
    publish(q, ap, header(HSA_PACKET_TYPE_BARRIER_AND));
    assert_eq!(
        unsafe {
            h::hsa_signal_wait_scacquire(or_done, HSA_SIGNAL_CONDITION_EQ, 0, freq() / 20, HSA_WAIT_STATE_BLOCKED)
        },
        1
    );
    unsafe { h::hsa_signal_store_screlease(b, 0) };
    assert_eq!(
        unsafe {
            h::hsa_signal_wait_scacquire(or_done, HSA_SIGNAL_CONDITION_EQ, 0, 5 * freq(), HSA_WAIT_STATE_BLOCKED)
        },
        0
    );
    assert_eq!(
        unsafe {
            h::hsa_signal_wait_scacquire(and_done, HSA_SIGNAL_CONDITION_EQ, 0, freq() / 20, HSA_WAIT_STATE_BLOCKED)
        },
        1
    );
    unsafe { h::hsa_signal_store_screlease(a, 0) };
    assert_eq!(
        unsafe {
            h::hsa_signal_wait_scacquire(and_done, HSA_SIGNAL_CONDITION_EQ, 0, 5 * freq(), HSA_WAIT_STATE_BLOCKED)
        },
        0
    );
    // An AMD barrier-value packet: waits until (value & mask) meets the condition.
    let (v, value_done) = (signal(0), signal(1));
    let vp = hsa_amd_barrier_value_packet_t {
        signal: v,
        value: 0x10,
        mask: 0xf0,
        cond: HSA_SIGNAL_CONDITION_EQ,
        completion_signal: value_done,
        ..Default::default()
    };
    let vendor = header(HSA_PACKET_TYPE_VENDOR_SPECIFIC) | HSA_AMD_PACKET_TYPE_BARRIER_VALUE << 16;
    publish(q, vp, vendor);
    unsafe { h::hsa_signal_store_screlease(v, 0x1f) };
    assert_eq!(
        unsafe {
            h::hsa_signal_wait_scacquire(value_done, HSA_SIGNAL_CONDITION_EQ, 0, 5 * freq(), HSA_WAIT_STATE_BLOCKED)
        },
        0
    );
    // A dispatch of an unknown kernel object inactivates the queue through its error callback.
    p.kernel_object = 0x1000;
    p.completion_signal = hsa_signal_t { handle: 0 };
    publish(q, p, header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | setup << 16);
    let start = std::time::Instant::now();
    while ERRORS.load(Ordering::Acquire) == 0 && start.elapsed().as_secs() < 5 {
        std::thread::yield_now();
    }
    assert_eq!(ERRORS.load(Ordering::Acquire), HSA_STATUS_ERROR_ILLEGAL_INSTRUCTION);
    let mut agent = hsa_agent_t { handle: 0 };
    ok!(h::hsa_amd_queue_get_info(q, HSA_AMD_QUEUE_INFO_AGENT, (&raw mut agent).cast()));
    assert_eq!(agent.handle, g.handle);
    ok!(h::hsa_queue_destroy(q));
    ok!(h::hsa_executable_destroy(exe));
}
