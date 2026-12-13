//! AMD SMI (`libamd_smi.so.26`) on its copy of ROCm SMI (`crate::rsmi`), as AMD SMI 26.2 is built (`amd_smi.cc`,
//! `amd_smi_system.cc`). A GPU query goes through `rsmi_wrapper`'s checks (`check_init`, then the handle: null is
//! `AMDSMI_STATUS_INVAL`, unknown `AMDSMI_STATUS_NOT_FOUND`, not a GPU `AMDSMI_STATUS_NOT_SUPPORTED`) and maps ROCm
//! SMI's status (`rsmi_status_map` of `amd_smi_common.h`). Composite queries (activity, power, clocks, PCIe) read the
//! GPU metrics table as AMD SMI does. The CPU side (E-SMI) behaves as AMD SMI does on a host without the E-SMI
//! drivers (amd_hsmp, amd_energy, msr): initializing CPUs fails with E-SMI's `ESMI_NO_DRV`, and a CPU query of a
//! processor fails with E-SMI's status for an uninitialized library.

// The C functions' safety contract is the C API's: the pointers the caller passes are valid for what the API
// documents.
#![allow(clippy::missing_safety_doc)]

use crate::dev;
use crate::metrics;
use crate::nvml;
use crate::rsmi::{self, S};
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::sync::{Mutex, MutexGuard};
use zlocm_smi_sys::*;

use amdsmi_status_t::*;
type A = amdsmi_status_t::Type;
type H = amdsmi_processor_handle;

library_entry!(crate::entry::AmdSmi);

mod compat;
pub use compat::*;

/// A processor: its type and index (the GPU's ROCm SMI index, a CPU's socket or core).
struct Proc {
    kind: processor_type_t,
    index: u32,
}

/// A socket: its id (`DDDD:BB:DD` of a GPU's PCI location, a CPU socket's number) and processors.
struct Socket {
    id: CString,
    procs: Vec<*mut Proc>,
}

/// What `amdsmi_init` set up. The processors and sockets are boxed: their addresses are the handles.
struct State {
    refs: u32,
    gpus: bool,
    esmi_tried: bool,
    #[allow(clippy::vec_box)]
    sockets: Vec<Box<Socket>>,
    #[allow(clippy::vec_box)]
    procs: Vec<Box<Proc>>,
}

// SAFETY: the raw pointers point into the boxes the state owns, used under its lock.
unsafe impl Send for State {}

fn state() -> MutexGuard<'static, State> {
    static STATE: Mutex<State> =
        Mutex::new(State { refs: 0, gpus: false, esmi_tried: false, sockets: Vec::new(), procs: Vec::new() });
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `rsmi_to_amdsmi_status` (`rsmi_status_map` of `amd_smi_common.h`; `AMDSMI_STATUS_MAP_ERROR` for the rest).
pub fn map(s: S) -> A {
    use rsmi_status_t::*;
    match s {
        RSMI_STATUS_SUCCESS => AMDSMI_STATUS_SUCCESS,
        RSMI_STATUS_INVALID_ARGS => AMDSMI_STATUS_INVAL,
        RSMI_STATUS_NOT_SUPPORTED => AMDSMI_STATUS_NOT_SUPPORTED,
        RSMI_STATUS_FILE_ERROR => AMDSMI_STATUS_FILE_ERROR,
        RSMI_STATUS_PERMISSION => AMDSMI_STATUS_NO_PERM,
        RSMI_STATUS_OUT_OF_RESOURCES => AMDSMI_STATUS_OUT_OF_RESOURCES,
        RSMI_STATUS_INTERNAL_EXCEPTION => AMDSMI_STATUS_INTERNAL_EXCEPTION,
        RSMI_STATUS_INPUT_OUT_OF_BOUNDS => AMDSMI_STATUS_INPUT_OUT_OF_BOUNDS,
        RSMI_STATUS_INIT_ERROR => AMDSMI_STATUS_NOT_INIT,
        RSMI_STATUS_NOT_YET_IMPLEMENTED => AMDSMI_STATUS_NOT_YET_IMPLEMENTED,
        RSMI_STATUS_NOT_FOUND => AMDSMI_STATUS_NOT_FOUND,
        RSMI_STATUS_INSUFFICIENT_SIZE => AMDSMI_STATUS_INSUFFICIENT_SIZE,
        RSMI_STATUS_INTERRUPT => AMDSMI_STATUS_INTERRUPT,
        RSMI_STATUS_UNEXPECTED_SIZE => AMDSMI_STATUS_UNEXPECTED_SIZE,
        RSMI_STATUS_NO_DATA => AMDSMI_STATUS_NO_DATA,
        RSMI_STATUS_UNEXPECTED_DATA => AMDSMI_STATUS_UNEXPECTED_DATA,
        RSMI_STATUS_BUSY => AMDSMI_STATUS_BUSY,
        RSMI_STATUS_REFCOUNT_OVERFLOW => AMDSMI_STATUS_REFCOUNT_OVERFLOW,
        RSMI_STATUS_SETTING_UNAVAILABLE => AMDSMI_STATUS_SETTING_UNAVAILABLE,
        RSMI_STATUS_AMDGPU_RESTART_ERR => AMDSMI_STATUS_AMDGPU_RESTART_ERR,
        RSMI_STATUS_UNKNOWN_ERROR => AMDSMI_STATUS_UNKNOWN_ERROR,
        _ => AMDSMI_STATUS_MAP_ERROR,
    }
}

fn run(f: impl FnOnce() -> Result<(), A>) -> A {
    match f() {
        Ok(()) => AMDSMI_STATUS_SUCCESS,
        Err(s) => s,
    }
}

fn ok(s: A) -> Result<(), A> {
    if s == AMDSMI_STATUS_SUCCESS { Ok(()) } else { Err(s) }
}

/// `AMDSMI_CHECK_INIT`.
fn check_init() -> Result<(), A> {
    if state().refs == 0 { Err(AMDSMI_STATUS_NOT_INIT) } else { Ok(()) }
}

/// `handle_to_processor`: the processor's type and index.
fn processor(h: H) -> Result<(processor_type_t, u32), A> {
    if h.is_null() {
        return Err(AMDSMI_STATUS_INVAL);
    }
    let st = state();
    st.procs
        .iter()
        .find(|p| std::ptr::eq(&***p, h.cast::<Proc>()))
        .map(|p| (p.kind, p.index))
        .ok_or(AMDSMI_STATUS_NOT_FOUND)
}

/// `get_gpu_device_from_handle`: the GPU's ROCm SMI index.
fn gpu(h: H) -> Result<u32, A> {
    check_init()?;
    match processor(h)? {
        (AMDSMI_PROCESSOR_TYPE_AMD_GPU, i) => Ok(i),
        _ => Err(AMDSMI_STATUS_NOT_SUPPORTED),
    }
}

/// The GPU's device.
fn gpu_dev(h: H) -> Result<dev::Dev, A> {
    let i = gpu(h)?;
    rsmi::dev(i).map_err(|_| AMDSMI_STATUS_NOT_FOUND)
}

/// `rsmi_wrapper`: `f` on the GPU's ROCm SMI index.
fn rs(h: H, f: impl FnOnce(u32) -> S) -> A {
    run(|| {
        let i = gpu(h)?;
        let mut n = 0;
        rsmi::rsmi_num_monitor_devices(Some(&mut n));
        if i + 1 > n {
            return Err(AMDSMI_STATUS_NOT_FOUND);
        }
        ok(map(f(i)))
    })
}

fn ptr<T>(o: Option<&mut T>) -> *mut T {
    o.map_or(std::ptr::null_mut(), |r| r as *mut T)
}

/// `strncpy` into a C array, then the terminating 0 the array has room for.
fn put(dst: &mut [c_char], s: &str) {
    dst.fill(0);
    let room = dst.len().saturating_sub(1);
    for (d, b) in dst.iter_mut().zip(s.bytes().take(room)) {
        *d = b as c_char;
    }
}

// ---- Initialization, sockets and processors ------------------------------------------------------------------

/// The message AMD SMI prints when E-SMI's initialization fails (`populate_amd_cpus`).
const ESMI_NO_DRIVERS: &str = "\tESMI Not initialized, drivers not found ";

/// E-SMI's `ESMI_NO_DRV`, which `amdsmi_init` returns as is when CPUs cannot be initialized.
const ESMI_NO_DRV: A = 5;

/// E-SMI's statuses AMD SMI maps (`esmi_status_map` of `amd_smi_common.h`), and their messages
/// (`esmi_get_err_msg`).
const ESMI: &[(u32, A, &CStr)] = &[
    (0, AMDSMI_STATUS_SUCCESS, c"Success"),
    (1, AMDSMI_STATUS_NO_ENERGY_DRV, c"Energy driver not present"),
    (2, AMDSMI_STATUS_NO_MSR_DRV, c"MSR driver not present"),
    (3, AMDSMI_STATUS_NO_HSMP_DRV, c"HSMP driver not present"),
    (4, AMDSMI_STATUS_NO_HSMP_SUP, c"HSMP interface not supported/enabled"),
    (5, AMDSMI_STATUS_NO_DRV, c"Both Energy, HSMP drivers not present"),
    (6, AMDSMI_STATUS_FILE_NOT_FOUND, c"Entry not found"),
    (7, AMDSMI_STATUS_BUSY, c"Device busy or core offline"),
    (8, AMDSMI_STATUS_NO_PERM, c"Invalid permissions"),
    (9, AMDSMI_STATUS_NOT_SUPPORTED, c"Not Supported"),
    (10, AMDSMI_STATUS_FILE_ERROR, c"File Error"),
    (11, AMDSMI_STATUS_INTERRUPT, c"Task Interrupted"),
    (12, AMDSMI_STATUS_IO, c"I/O Error"),
    (13, AMDSMI_STATUS_UNEXPECTED_SIZE, c"I/O Error"),
    (14, AMDSMI_STATUS_UNKNOWN_ERROR, c"Unknown error"),
    (15, AMDSMI_STATUS_ARG_PTR_NULL, c"Invalid buffer"),
    (16, AMDSMI_STATUS_OUT_OF_RESOURCES, c"Memory Error"),
    (17, AMDSMI_STATUS_NOT_INIT, c"ESMI not initialized"),
    (18, AMDSMI_STATUS_INVAL, c"Input value is invalid"),
    (19, AMDSMI_STATUS_HSMP_TIMEOUT, c"HSMP message timed out"),
    (20, AMDSMI_STATUS_NO_HSMP_MSG_SUP, c"HSMP message/command not supported"),
];

/// `amdsmi_errno_to_esmi_status`: an E-SMI status as AMD SMI's (success for one it does not map).
fn esmi(e: u32) -> A {
    ESMI.iter().find(|x| x.0 == e).map_or(AMDSMI_STATUS_SUCCESS, |x| x.1)
}

/// The status of an E-SMI query: `ESMI_IO_ERROR` before E-SMI was ever initialized (it has no state), then
/// `ESMI_NOT_INITIALIZED` (`CHECK_ESMI_GET_INPUT` and the like of `e_smi.c`).
fn esmi_failure() -> A {
    if state().esmi_tried { esmi(17) } else { esmi(12) }
}

/// Releases what `init` set up (`AMDSmiSystem::cleanup`).
fn cleanup(st: &mut State) {
    if st.gpus {
        rsmi::rsmi_shut_down();
        st.gpus = false;
    }
    st.sockets.clear();
    st.procs.clear();
}

pub fn amdsmi_init(init_flags: u64) -> A {
    let mut st = state();
    if st.refs > 0 {
        st.refs += 1;
        return AMDSMI_STATUS_SUCCESS;
    }
    if init_flags & u64::from(amdsmi_init_flags_t::AMDSMI_INIT_AMD_GPUS) != 0 {
        cleanup(&mut st);
        if rsmi::rsmi_init(0) != rsmi_status_t::RSMI_STATUS_SUCCESS {
            return AMDSMI_STATUS_DRIVER_NOT_LOADED;
        }
        st.gpus = true;
        let devs = rsmi::state().devs.clone();
        for (i, d) in devs.iter().enumerate() {
            let id = format!("{:04X}:{:02X}:{:02X}", d.pci.domain, d.pci.bus, d.pci.device);
            let mut p = Box::new(Proc { kind: AMDSMI_PROCESSOR_TYPE_AMD_GPU, index: i as u32 });
            let raw: *mut Proc = &mut *p;
            st.procs.push(p);
            let id = CString::new(id).unwrap();
            match st.sockets.iter_mut().find(|s| s.id == id) {
                Some(s) => s.procs.push(raw),
                None => st.sockets.push(Box::new(Socket { id, procs: vec![raw] })),
            }
        }
    }
    if init_flags & u64::from(amdsmi_init_flags_t::AMDSMI_INIT_AMD_CPUS) != 0 {
        st.esmi_tried = true;
        println!("{ESMI_NO_DRIVERS}");
        return ESMI_NO_DRV;
    }
    st.refs += 1;
    AMDSMI_STATUS_SUCCESS
}

pub fn amdsmi_shut_down() -> A {
    let mut st = state();
    if st.refs == 0 {
        return AMDSMI_STATUS_SUCCESS;
    }
    st.refs -= 1;
    if st.refs == 0 {
        cleanup(&mut st);
    }
    AMDSMI_STATUS_SUCCESS
}

pub fn amdsmi_get_socket_handles(
    socket_count: Option<&mut u32>,
    socket_handles: Option<&mut amdsmi_socket_handle>,
) -> A {
    run(|| {
        check_init()?;
        let n = socket_count.ok_or(AMDSMI_STATUS_INVAL)?;
        let st = state();
        let size = st.sockets.len() as u32;
        let Some(out) = socket_handles else {
            *n = size;
            return Ok(());
        };
        *n = (*n).min(size);
        let out: *mut amdsmi_socket_handle = out;
        for (i, s) in st.sockets.iter().take(*n as usize).enumerate() {
            // SAFETY: the caller passes room for `*n` handles.
            unsafe { *out.add(i) = (&**s as *const Socket).cast_mut().cast() };
        }
        Ok(())
    })
}

/// `handle_to_socket`: the socket's id and processors (`AMDSMI_STATUS_INVAL` for an unknown socket).
fn socket(h: amdsmi_socket_handle) -> Result<(CString, Vec<*mut Proc>), A> {
    if h.is_null() {
        return Err(AMDSMI_STATUS_INVAL);
    }
    let st = state();
    st.sockets
        .iter()
        .find(|s| std::ptr::eq(&***s, h.cast::<Socket>()))
        .map(|s| (s.id.clone(), s.procs.clone()))
        .ok_or(AMDSMI_STATUS_INVAL)
}

pub fn amdsmi_get_socket_info(socket_handle: amdsmi_socket_handle, len: usize, name: Option<&mut c_char>) -> A {
    run(|| {
        check_init()?;
        let name = ptr(name);
        if socket_handle.is_null() || name.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let (id, _) = socket(socket_handle)?;
        // `strncpy(name, id, len)`.
        let bytes = id.as_bytes();
        for i in 0..len {
            // SAFETY: the caller passes `len` bytes.
            unsafe { *name.add(i) = bytes.get(i).map_or(0, |b| *b as c_char) };
        }
        Ok(())
    })
}

/// A socket's processors of a type (any for `None`) into `handles` (`count` of them), or their number.
fn list_processors(
    socket_handle: amdsmi_socket_handle,
    kind: Option<processor_type_t>,
    handles: *mut H,
    count: Option<&mut u32>,
) -> A {
    run(|| {
        check_init()?;
        let n = count.ok_or(AMDSMI_STATUS_INVAL)?;
        let (_, procs) = socket(socket_handle)?;
        let procs: Vec<*mut Proc> = {
            let _st = state();
            // SAFETY: the socket's processors are live boxes of the state.
            procs.into_iter().filter(|p| kind.is_none_or(|k| unsafe { (**p).kind } == k)).collect()
        };
        if handles.is_null() {
            *n = procs.len() as u32;
            return Ok(());
        }
        *n = (*n).min(procs.len() as u32);
        for (i, p) in procs.iter().take(*n as usize).enumerate() {
            // SAFETY: the caller passes room for `*n` handles.
            unsafe { *handles.add(i) = p.cast() };
        }
        Ok(())
    })
}

pub fn amdsmi_get_processor_handles(
    socket_handle: amdsmi_socket_handle,
    processor_count: Option<&mut u32>,
    processor_handles: Option<&mut H>,
) -> A {
    list_processors(socket_handle, None, ptr(processor_handles), processor_count)
}

pub fn amdsmi_get_processor_handles_by_type(
    socket_handle: amdsmi_socket_handle,
    processor_type: processor_type_t,
    processor_handles: Option<&mut H>,
    processor_count: Option<&mut u32>,
) -> A {
    list_processors(socket_handle, Some(processor_type), ptr(processor_handles), processor_count)
}

pub fn amdsmi_get_processor_type(processor_handle: H, processor_type: Option<&mut processor_type_t>) -> A {
    run(|| {
        check_init()?;
        let t = processor_type.ok_or(AMDSMI_STATUS_INVAL)?;
        *t = processor(processor_handle)?.0;
        Ok(())
    })
}

pub fn amdsmi_get_processor_info(processor_handle: H, len: usize, name: Option<&mut c_char>) -> A {
    run(|| {
        check_init()?;
        let name = ptr(name);
        if processor_handle.is_null() || name.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let (_, index) = processor(processor_handle)?;
        let id = index.to_string();
        for i in 0..len {
            // SAFETY: the caller passes `len` bytes.
            unsafe { *name.add(i) = id.as_bytes().get(i).map_or(0, |b| *b as c_char) };
        }
        Ok(())
    })
}

pub unsafe fn amdsmi_get_processor_count_from_handles(
    processor_handles: Option<&mut H>,
    processor_count: Option<&mut u32>,
    nr_cpusockets: Option<&mut u32>,
    nr_cpucores: Option<&mut u32>,
    nr_gpus: Option<&mut u32>,
) -> A {
    run(|| {
        check_init()?;
        let handles = ptr(processor_handles);
        let n = processor_count.ok_or(AMDSMI_STATUS_INVAL)?;
        if handles.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let (mut sockets, mut cores, mut gpus) = (0, 0, 0);
        for i in 0..*n as usize {
            // SAFETY: the caller passes `*n` handles.
            match processor(unsafe { *handles.add(i) })?.0 {
                AMDSMI_PROCESSOR_TYPE_AMD_CPU => sockets += 1,
                AMDSMI_PROCESSOR_TYPE_AMD_CPU_CORE => cores += 1,
                AMDSMI_PROCESSOR_TYPE_AMD_GPU => gpus += 1,
                _ => {}
            }
        }
        let (Some(s), Some(c), Some(g)) = (nr_cpusockets, nr_cpucores, nr_gpus) else {
            return Err(AMDSMI_STATUS_INVAL);
        };
        (*s, *c, *g) = (sockets, cores, gpus);
        Ok(())
    })
}

/// `amdsmi_bdf_t` of a device: function, device, bus and domain from bit 0 up (3, 5, 8 and 48 bits).
fn bdf(d: &dev::Dev) -> amdsmi_bdf_t {
    amdsmi_bdf_t { as_uint: u64::from(d.pci.domain) << 16 | u64::from(d.pci.bus) << 8 | u64::from(d.pci.device) << 3 }
}

pub fn amdsmi_get_processor_handle_from_bdf(bdf_: amdsmi_bdf_t, processor_handle: Option<&mut H>) -> A {
    run(|| {
        check_init()?;
        let out = processor_handle.ok_or(AMDSMI_STATUS_INVAL)?;
        // SAFETY: every bit pattern is a valid `u64`.
        let want = unsafe { bdf_.as_uint };
        let gpus: Vec<(*mut Proc, u32)> = state()
            .procs
            .iter()
            .filter(|p| p.kind == AMDSMI_PROCESSOR_TYPE_AMD_GPU)
            .map(|p| ((&**p as *const Proc).cast_mut(), p.index))
            .collect();
        for (p, i) in gpus {
            let d = rsmi::dev(i).map_err(|_| AMDSMI_STATUS_NOT_FOUND)?;
            // SAFETY: as above.
            if unsafe { bdf(&d).as_uint } == want {
                *out = p.cast();
                return Ok(());
            }
        }
        Err(AMDSMI_STATUS_API_FAILED)
    })
}

pub fn amdsmi_get_gpu_device_bdf(processor_handle: H, bdf_: Option<&mut amdsmi_bdf_t>) -> A {
    run(|| {
        check_init()?;
        let out = bdf_.ok_or(AMDSMI_STATUS_INVAL)?;
        *out = bdf(&gpu_dev(processor_handle)?);
        Ok(())
    })
}

pub fn amdsmi_get_gpu_bdf_id(processor_handle: H, bdfid: Option<&mut u64>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_pci_id_get(i, bdfid))
}

/// `amdsmi_uuid_gen` (`amd_smi_uuid.cc`): a version 1 UUID of the device ID, function 0xff and the 64-bit unique ID.
fn uuid(serial: u64, did: u16) -> String {
    let time_low = u32::from(did) | 0xff << 16 | ((serial >> 56) as u32 & 0xff) << 24;
    let asic_6 = (serial >> 48) as u8;
    let asic_4 = (serial >> 32) as u16;
    format!("{time_low:08x}-0000-1000-80{asic_6:02x}-{asic_4:04x}{:08x}", serial as u32)
}

pub fn amdsmi_get_gpu_device_uuid(
    processor_handle: H,
    uuid_length: Option<&mut c_uint>,
    uuid_: Option<&mut c_char>,
) -> A {
    run(|| {
        check_init()?;
        let out = ptr(uuid_);
        let Some(len) = uuid_length else { return Err(AMDSMI_STATUS_INVAL) };
        if out.is_null() || *len < AMDSMI_GPU_UUID_SIZE {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let mut id = u16::MAX;
        if rs(processor_handle, |i| rsmi::rsmi_dev_id_get(i, Some(&mut id))) != AMDSMI_STATUS_SUCCESS {
            id = u16::MAX;
        }
        let mut serial = 0;
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_unique_id_get(i, Some(&mut serial))))?;
        let s = uuid(serial, id);
        // SAFETY: `*len` >= 38 bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(s.as_ptr().cast(), out, s.len());
            *out.add(s.len()) = 0;
        }
        Ok(())
    })
}

pub fn amdsmi_get_gpu_enumeration_info(processor_handle: H, info: Option<&mut amdsmi_enumeration_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        info.drm_card = d.card().unwrap_or(u32::MAX);
        info.drm_render = d.render_minor().unwrap_or(u32::MAX);
        info.hsa_id = u32::MAX;
        info.hip_id = u32::MAX;
        let mut kfd = amdsmi_kfd_info_t::default();
        if amdsmi_get_gpu_kfd_info(processor_handle, Some(&mut kfd)) == AMDSMI_STATUS_SUCCESS {
            // HIP numbers the GPUs from the lowest KFD GPU node.
            info.hsa_id = kfd.node_id;
            info.hip_id = kfd.node_id - rsmi::node_id(0);
        }
        let mut serial = 0;
        let _ = rs(processor_handle, |i| rsmi::rsmi_dev_unique_id_get(i, Some(&mut serial)));
        put(&mut info.hip_uuid, &format!("GPU-{serial:016x}"));
        Ok(())
    })
}

pub fn amdsmi_get_gpu_kfd_info(processor_handle: H, info: Option<&mut amdsmi_kfd_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let (mut id, mut node, mut part) = (0u64, 0u32, 0u32);
        info.kfd_id = u64::MAX;
        if rs(processor_handle, |i| rsmi::rsmi_dev_guid_get(i, Some(&mut id))) == AMDSMI_STATUS_SUCCESS {
            info.kfd_id = id;
        }
        info.node_id = u32::MAX;
        if rs(processor_handle, |i| rsmi::rsmi_dev_node_id_get(i, Some(&mut node))) == AMDSMI_STATUS_SUCCESS {
            info.node_id = node;
        }
        info.current_partition_id = u32::MAX;
        if rs(processor_handle, |i| rsmi::rsmi_dev_partition_id_get(i, Some(&mut part))) == AMDSMI_STATUS_SUCCESS {
            info.current_partition_id = part;
        }
        Ok(())
    })
}

// ---- Static information --------------------------------------------------------------------------------------

pub fn amdsmi_get_gpu_asic_info(processor_handle: H, info: Option<&mut amdsmi_asic_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        put(&mut info.market_name, "");
        info.vendor_id = u32::MAX;
        put(&mut info.vendor_name, "");
        info.subvendor_id = u32::MAX;
        info.device_id = u64::MAX;
        info.rev_id = u32::from(u16::MAX);
        put(&mut info.asic_serial, "");
        info.oam_id = u32::MAX;
        info.num_of_compute_units = u32::MAX;
        info.target_graphics_version = u64::MAX;
        info.subsystem_id = u32::MAX;
        let d = gpu_dev(processor_handle)?;
        put(&mut info.asic_serial, "ffffffffffffffff");
        let (mut serial, mut v16, mut v64) = (0u64, 0u16, 0u64);
        if rs(processor_handle, |i| rsmi::rsmi_dev_unique_id_get(i, Some(&mut serial))) == AMDSMI_STATUS_SUCCESS {
            put(&mut info.asic_serial, &format!("{serial:016x}"));
        }
        if rs(processor_handle, |i| rsmi::rsmi_dev_subsystem_vendor_id_get(i, Some(&mut v16))) == AMDSMI_STATUS_SUCCESS
        {
            info.subvendor_id = u32::from(v16);
        }
        if rs(processor_handle, |i| rsmi::rsmi_dev_subsystem_id_get(i, Some(&mut v16))) == AMDSMI_STATUS_SUCCESS {
            info.subsystem_id = u32::from(v16);
        }
        put(&mut info.vendor_name, dev::AMD_VENDOR_NAME);
        if rs(processor_handle, |i| rsmi::rsmi_dev_xgmi_physical_id_get(i, Some(&mut v16))) == AMDSMI_STATUS_SUCCESS {
            info.oam_id = u32::from(v16);
        }
        if let Some(cu) = d.compute_units() {
            info.num_of_compute_units = cu;
        }
        if rs(processor_handle, |i| rsmi::rsmi_dev_target_graphics_version_get(i, Some(&mut v64)))
            == AMDSMI_STATUS_SUCCESS
        {
            info.target_graphics_version = v64;
        }
        if rs(processor_handle, |i| rsmi::rsmi_dev_id_get(i, Some(&mut v16))) == AMDSMI_STATUS_SUCCESS {
            info.device_id = u64::from(v16);
        }
        if rs(processor_handle, |i| rsmi::rsmi_dev_vendor_id_get(i, Some(&mut v16))) == AMDSMI_STATUS_SUCCESS {
            info.vendor_id = u32::from(v16);
        }
        put(&mut info.market_name, &d.name());
        if let Some(rev) = d.sysfs_hex("revision") {
            info.rev_id = rev as u32;
        }
        Ok(())
    })
}

/// The board: model (the board's part number), serial, name and maker (`smi_amdgpu_get_board_info`, then ROCm
/// SMI's serial, name and vendor name where the board's files give none).
pub fn amdsmi_get_gpu_board_info(processor_handle: H, board_info: Option<&mut amdsmi_board_info_t>) -> A {
    run(|| {
        check_init()?;
        let b = board_info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        // SAFETY: plain C arrays and integers; all zeros is empty.
        *b = unsafe { std::mem::zeroed() };
        if let Ok(pn) = nvml::string(|s, n| crate::nv!(nvmlDeviceGetBoardPartNumber(d.handle, s, n))) {
            put(&mut b.model_number, &pn);
        }
        let _ = rs(processor_handle, |i| unsafe {
            rsmi::rsmi_dev_serial_number_get(i, b.product_serial.as_mut_ptr(), 256)
        });
        // SAFETY: a buffer of that length (the caller's, or the record's 256-byte field).
        let _ = rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_name_get(i, b.product_name.as_mut_ptr(), 256) });
        let _ = rs(processor_handle, |i| unsafe {
            rsmi::rsmi_dev_vendor_name_get(i, b.manufacturer_name.as_mut_ptr(), 256)
        });
        Ok(())
    })
}

/// The VBIOS: its version (NVML's) and the board's part number; amdgpu's name, build date and boot firmware have
/// no counterpart.
pub fn amdsmi_get_gpu_vbios_info(processor_handle: H, info: Option<&mut amdsmi_vbios_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        // SAFETY: as above.
        *info = unsafe { std::mem::zeroed() };
        // SAFETY: a buffer of that length (the caller's, or the record's 256-byte field).
        ok(rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_vbios_version_get(i, info.version.as_mut_ptr(), 256) }))?;
        if let Ok(pn) = nvml::string(|s, n| crate::nv!(nvmlDeviceGetBoardPartNumber(d.handle, s, n))) {
            put(&mut info.part_number, &pn);
        }
        Ok(())
    })
}

/// The driver: the loaded NVIDIA kernel module's version and name.
pub fn amdsmi_get_gpu_driver_info(processor_handle: H, info: Option<&mut amdsmi_driver_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        gpu(processor_handle)?;
        put(&mut info.driver_version, &rsmi::driver_version());
        put(&mut info.driver_date, "");
        put(&mut info.driver_name, "nvidia");
        Ok(())
    })
}

pub fn amdsmi_get_gpu_vram_info(processor_handle: H, info: Option<&mut amdsmi_vram_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        info.vram_type = amdsmi_vram_type_t::AMDSMI_VRAM_TYPE_UNKNOWN;
        info.vram_size = 0;
        put(&mut info.vram_vendor, "UNKNOWN");
        info.vram_bit_width = u32::MAX;
        info.vram_max_bandwidth = u64::MAX;
        let mut bits = 0;
        if crate::nv!(nvmlDeviceGetMemoryBusWidth(d.handle, &mut bits)).is_ok() {
            info.vram_bit_width = bits;
        }
        if let Ok(m) = metrics::amdsmi(&d) {
            info.vram_max_bandwidth = m.vram_max_bandwidth;
        }
        let mut total = 0;
        if rs(processor_handle, |i| {
            rsmi::rsmi_dev_memory_total_get(i, rsmi_memory_type_t::RSMI_MEM_TYPE_VRAM, Some(&mut total))
        }) == AMDSMI_STATUS_SUCCESS
        {
            info.vram_size = total / (1024 * 1024);
        }
        Ok(())
    })
}

pub fn amdsmi_get_gpu_vram_usage(processor_handle: H, vram_info: Option<&mut amdsmi_vram_usage_t>) -> A {
    run(|| {
        check_init()?;
        let v = vram_info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        let (total, used) = rsmi::memory(&d, rsmi_memory_type_t::RSMI_MEM_TYPE_VRAM).map_err(map)?;
        v.vram_total = (total / (1024 * 1024)) as u32;
        v.vram_used = (used / (1024 * 1024)) as u32;
        Ok(())
    })
}

pub fn amdsmi_get_gpu_cache_info(processor_handle: H, info: Option<&mut amdsmi_gpu_cache_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        // The GPU's L2, shared by every compute unit (CUDA's L2 size).
        let l2 = dev::cuda_attribute(&d, dev::CU_L2_CACHE_SIZE).ok_or(AMDSMI_STATUS_NOT_SUPPORTED)?;
        info.num_cache_types = 1;
        info.cache[0] = amdsmi_gpu_cache_info_t_cache_ {
            cache_properties: amdsmi_cache_property_type_t::AMDSMI_CACHE_PROPERTY_DATA_CACHE
                | amdsmi_cache_property_type_t::AMDSMI_CACHE_PROPERTY_SIMD_CACHE,
            cache_size: (l2 / 1024) as u32,
            cache_level: 2,
            max_num_cu_shared: d.compute_units().unwrap_or(0),
            num_cache_instance: 1,
            reserved: [0; 3],
        };
        Ok(())
    })
}

pub fn amdsmi_get_fw_info(processor_handle: H, info: Option<&mut amdsmi_fw_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        // SAFETY: as above.
        *info = unsafe { std::mem::zeroed() };
        // Each block whose firmware version ROCm SMI reads (none on an NVIDIA GPU).
        for block in 0..=rsmi_fw_block_t::RSMI_FW_BLOCK_LAST {
            let mut v = 0;
            if rs(processor_handle, |i| rsmi::rsmi_dev_firmware_version_get(i, block, Some(&mut v)))
                == AMDSMI_STATUS_SUCCESS
            {
                let e = &mut info.fw_info_list[info.num_fw_info as usize];
                e.fw_version = v;
                info.num_fw_info += 1;
            }
        }
        Ok(())
    })
}

pub fn amdsmi_get_lib_version(version: Option<&mut amdsmi_version_t>) -> A {
    let Some(v) = version else { return AMDSMI_STATUS_INVAL };
    *v = amdsmi_version_t {
        major: AMDSMI_LIB_VERSION_MAJOR,
        minor: AMDSMI_LIB_VERSION_MINOR,
        release: AMDSMI_LIB_VERSION_RELEASE,
        build: c"26.2.2".as_ptr(),
    };
    AMDSMI_STATUS_SUCCESS
}

pub fn amdsmi_get_gpu_id(processor_handle: H, id: Option<&mut u16>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_id_get(i, id))
}

pub fn amdsmi_get_gpu_revision(processor_handle: H, revision: Option<&mut u16>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_revision_get(i, revision))
}

pub fn amdsmi_get_gpu_vendor_name(processor_handle: H, name: Option<&mut c_char>, len: usize) -> A {
    // SAFETY: a buffer of that length (the caller's, or the record's 256-byte field).
    rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_vendor_name_get(i, ptr(name), len) })
}

pub fn amdsmi_get_gpu_vram_vendor(processor_handle: H, brand: Option<&mut c_char>, len: u32) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_vram_vendor_get(i, ptr(brand), len))
}

pub fn amdsmi_get_gpu_subsystem_id(processor_handle: H, id: Option<&mut u16>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_subsystem_id_get(i, id))
}

pub fn amdsmi_get_gpu_subsystem_name(processor_handle: H, name: Option<&mut c_char>, len: usize) -> A {
    // SAFETY: a buffer of that length (the caller's, or the record's 256-byte field).
    rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_subsystem_name_get(i, ptr(name), len) })
}

pub fn amdsmi_get_gpu_virtualization_mode(
    processor_handle: H,
    mode: Option<&mut amdsmi_virtualization_mode_t::Type>,
) -> A {
    use amdsmi_virtualization_mode_t::*;
    run(|| {
        check_init()?;
        let m = mode.ok_or(AMDSMI_STATUS_INVAL)?;
        *m = AMDSMI_VIRTUALIZATION_MODE_UNKNOWN;
        let d = gpu_dev(processor_handle)?;
        let mut v = 0;
        crate::nv!(nvmlDeviceGetVirtualizationMode(d.handle, &mut v)).map_err(|e| map(rsmi::status(e)))?;
        // NVML: none, passthrough, vGPU (guest), host vGPU, host vSGA.
        *m = match v {
            0 => AMDSMI_VIRTUALIZATION_MODE_BAREMETAL,
            1 => AMDSMI_VIRTUALIZATION_MODE_PASSTHROUGH,
            2 => AMDSMI_VIRTUALIZATION_MODE_GUEST,
            3 | 4 => AMDSMI_VIRTUALIZATION_MODE_HOST,
            _ => AMDSMI_VIRTUALIZATION_MODE_UNKNOWN,
        };
        Ok(())
    })
}

// ---- Activity, power, clocks, temperatures -------------------------------------------------------------------

/// The metrics table (`amdsmi_get_gpu_metrics_info`).
fn table(processor_handle: H) -> Result<amdsmi_gpu_metrics_t, A> {
    // SAFETY: all zeros is a valid table.
    let mut m: amdsmi_gpu_metrics_t = unsafe { std::mem::zeroed() };
    ok(amdsmi_get_gpu_metrics_info(processor_handle, Some(&mut m)))?;
    Ok(m)
}

pub fn amdsmi_get_gpu_metrics_info(processor_handle: H, pgpu_metrics: Option<&mut amdsmi_gpu_metrics_t>) -> A {
    run(|| {
        check_init()?;
        let out = pgpu_metrics.ok_or(AMDSMI_STATUS_INVAL)?;
        ok(rs(processor_handle, |i| match rsmi::dev(i).and_then(|d| metrics::amdsmi(&d)) {
            Ok(m) => {
                *out = m;
                rsmi_status_t::RSMI_STATUS_SUCCESS
            }
            Err(e) => e,
        }))
    })
}

/// The metrics of the GPU's partition: the whole GPU's, as it is one partition.
pub fn amdsmi_get_gpu_partition_metrics_info(
    processor_handle: H,
    pgpu_metrics: Option<&mut amdsmi_gpu_metrics_t>,
) -> A {
    amdsmi_get_gpu_metrics_info(processor_handle, pgpu_metrics)
}

pub fn amdsmi_get_gpu_metrics_header_info(
    processor_handle: H,
    header_value: Option<&mut amd_metrics_table_header_t>,
) -> A {
    run(|| {
        check_init()?;
        let mut h = metrics_table_header_t::default();
        let present = header_value.is_some();
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_metrics_header_info_get(i, present.then_some(&mut h))))?;
        if let Some(out) = header_value {
            *out = amd_metrics_table_header_t {
                structure_size: h.structure_size,
                format_revision: h.format_revision,
                content_revision: h.content_revision,
            };
        }
        Ok(())
    })
}

pub fn amdsmi_get_gpu_activity(processor_handle: H, info: Option<&mut amdsmi_engine_usage_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        gpu(processor_handle)?;
        let m = table(processor_handle)?;
        info.gfx_activity = u32::from(m.average_gfx_activity);
        info.mm_activity = u32::from(m.average_mm_activity);
        info.umc_activity = u32::from(m.average_umc_activity);
        Ok(())
    })
}

pub fn amdsmi_get_gpu_busy_percent(processor_handle: H, gpu_busy_percent: Option<&mut u32>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_busy_percent_get(i, gpu_busy_percent))
}

pub fn amdsmi_get_utilization_count(
    processor_handle: H,
    utilization_counters: Option<&mut amdsmi_utilization_counter_t>,
    count: u32,
    timestamp: Option<&mut u64>,
) -> A {
    run(|| {
        let i = gpu(processor_handle)?;
        let (counters, ts) = (ptr(utilization_counters), ptr(timestamp));
        if counters.is_null() || count == 0 || ts.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let d = rsmi::dev(i).map_err(map)?;
        let m = metrics::rsmi(&d).map_err(map)?;
        for k in 0..count as usize {
            // SAFETY: the caller passes `count` counters.
            let c = unsafe { &mut *counters.add(k) };
            c.value = match c.type_ {
                amdsmi_utilization_counter_type_t::AMDSMI_COARSE_GRAIN_GFX_ACTIVITY => u64::from(m.gfx_activity_acc),
                amdsmi_utilization_counter_type_t::AMDSMI_COARSE_GRAIN_MEM_ACTIVITY => u64::from(m.mem_activity_acc),
                amdsmi_utilization_counter_type_t::AMDSMI_COARSE_DECODER_ACTIVITY => u64::from(m.average_mm_activity),
                amdsmi_utilization_counter_type_t::AMDSMI_FINE_GRAIN_GFX_ACTIVITY => {
                    c.fine_value = [u64::from(m.average_gfx_activity), 0, 0, 0];
                    c.fine_value_count = 1;
                    u64::from(m.average_gfx_activity)
                }
                amdsmi_utilization_counter_type_t::AMDSMI_FINE_GRAIN_MEM_ACTIVITY => {
                    c.fine_value = [u64::from(m.average_umc_activity), 0, 0, 0];
                    c.fine_value_count = 1;
                    u64::from(m.average_umc_activity)
                }
                amdsmi_utilization_counter_type_t::AMDSMI_FINE_DECODER_ACTIVITY => {
                    c.fine_value = [u64::from(m.vcn_activity[0]), 0, 0, 0];
                    c.fine_value_count = 1;
                    u64::from(m.vcn_activity[0])
                }
                _ => return Err(AMDSMI_STATUS_INVAL),
            };
        }
        // SAFETY: checked non-null.
        unsafe { *ts = m.system_clock_counter };
        Ok(())
    })
}

pub fn amdsmi_get_power_info(processor_handle: H, info: Option<&mut amdsmi_power_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        info.socket_power = 0xFFFF;
        info.current_socket_power = 0xFFFF;
        info.average_socket_power = 0xFFFF;
        info.gfx_voltage = 0xFFFF;
        info.soc_voltage = 0xFFFF;
        info.mem_voltage = 0xFFFF;
        info.power_limit = 0xFFFF;
        let m = table(processor_handle);
        if let Ok(m) = &m {
            info.current_socket_power = u32::from(m.current_socket_power);
            info.average_socket_power = u32::from(m.average_socket_power);
            info.gfx_voltage = u64::from(m.voltage_gfx);
            info.soc_voltage = u64::from(m.voltage_soc);
            info.mem_voltage = u64::from(m.voltage_mem);
            if m.current_socket_power != 0xFFFF {
                info.socket_power = u64::from(m.current_socket_power);
            } else if m.average_socket_power != 0xFFFF {
                info.socket_power = u64::from(m.average_socket_power);
            }
        }
        // The power cap in watts (`smi_amdgpu_get_power_cap`).
        let mut cap = 0;
        if crate::nv!(nvmlDeviceGetPowerManagementLimit(d.handle, &mut cap)).is_ok() {
            info.power_limit = cap / 1000;
        }
        m.map(|_| ())
    })
}

pub fn amdsmi_get_power_cap_info(
    processor_handle: H,
    sensor_ind: u32,
    info: Option<&mut amdsmi_power_cap_info_t>,
) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        *info = amdsmi_power_cap_info_t::default();
        let status = rs(processor_handle, |i| rsmi::rsmi_dev_power_cap_get(i, sensor_ind, Some(&mut info.power_cap)));
        info.dpm_cap =
            rsmi::frequencies(&d, rsmi_clk_type_t::RSMI_CLK_TYPE_SYS).map_or(0, |f| u64::from(f.num_supported));
        let _ = rs(processor_handle, |i| rsmi::rsmi_dev_power_cap_default_get(i, Some(&mut info.default_power_cap)));
        let _ = rs(processor_handle, |i| {
            rsmi::rsmi_dev_power_cap_range_get(
                i,
                sensor_ind,
                Some(&mut info.max_power_cap),
                Some(&mut info.min_power_cap),
            )
        });
        ok(status)
    })
}

/// The power caps: one, the package's (PPT0).
pub fn amdsmi_get_supported_power_cap(
    processor_handle: H,
    sensor_count: Option<&mut u32>,
    sensor_inds: Option<&mut u32>,
    sensor_types: Option<&mut amdsmi_power_cap_type_t::Type>,
) -> A {
    run(|| {
        check_init()?;
        let (Some(n), Some(inds), Some(types)) = (sensor_count, sensor_inds, sensor_types) else {
            return Err(AMDSMI_STATUS_INVAL);
        };
        ok(rs(processor_handle, |i| {
            if rsmi::dev(i).is_err() {
                return rsmi_status_t::RSMI_STATUS_INVALID_ARGS;
            }
            *n = 1;
            *inds = 0;
            *types = amdsmi_power_cap_type_t::AMDSMI_POWER_CAP_TYPE_PPT0;
            rsmi_status_t::RSMI_STATUS_SUCCESS
        }))
    })
}

pub fn amdsmi_set_power_cap(processor_handle: H, sensor_ind: u32, cap: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_power_cap_set(i, sensor_ind, cap))
}

pub fn amdsmi_is_gpu_power_management_enabled(processor_handle: H, enabled: Option<&mut bool>) -> A {
    run(|| {
        let e = enabled.ok_or(AMDSMI_STATUS_INVAL)?;
        *e = false;
        let d = gpu_dev(processor_handle)?;
        let mut cap = 0;
        *e = crate::nv!(nvmlDeviceGetPowerManagementLimit(d.handle, &mut cap)).is_ok();
        Ok(())
    })
}

pub fn amdsmi_get_energy_count(
    processor_handle: H,
    energy_accumulator: Option<&mut u64>,
    counter_resolution: Option<&mut f32>,
    timestamp: Option<&mut u64>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_energy_count_get(i, energy_accumulator, counter_resolution, timestamp))
}

/// The range of a clock in MHz (`smi_amdgpu_get_ranges`): graphics and memory clocks' DPM levels, and the video
/// clock's range.
fn clock_range(d: &dev::Dev, clk_type: amdsmi_clk_type_t::Type) -> Result<(u32, u32), A> {
    use amdsmi_clk_type_t::*;
    match clk_type {
        AMDSMI_CLK_TYPE_GFX => rsmi::clock_range(d, nvml::CLOCK_GRAPHICS).map_err(map),
        AMDSMI_CLK_TYPE_MEM => rsmi::clock_range(d, nvml::CLOCK_MEM).map_err(map),
        AMDSMI_CLK_TYPE_VCLK0 => {
            let mut max = 0;
            crate::nv!(nvmlDeviceGetMaxClockInfo(d.handle, nvml::CLOCK_VIDEO, &mut max))
                .map_err(|e| map(rsmi::status(e)))?;
            Ok((0, max))
        }
        _ => Err(AMDSMI_STATUS_NOT_SUPPORTED),
    }
}

pub fn amdsmi_get_clock_info(
    processor_handle: H,
    clk_type: amdsmi_clk_type_t::Type,
    info: Option<&mut amdsmi_clk_info_t>,
) -> A {
    use amdsmi_clk_type_t::*;
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        if clk_type > AMDSMI_CLK_TYPE__MAX {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let d = gpu_dev(processor_handle)?;
        let m = table(processor_handle)?;
        let (min, max) = clock_range(&d, clk_type)?;
        info.max_clk = max;
        info.min_clk = min;
        info.clk_deep_sleep = 0;
        info.clk = u32::from(match clk_type {
            AMDSMI_CLK_TYPE_GFX => m.current_gfxclk,
            AMDSMI_CLK_TYPE_MEM => m.current_uclk,
            AMDSMI_CLK_TYPE_VCLK0 => m.current_vclk0,
            AMDSMI_CLK_TYPE_VCLK1 => m.current_vclk1,
            AMDSMI_CLK_TYPE_DCLK0 => m.current_dclk0,
            AMDSMI_CLK_TYPE_DCLK1 => m.current_dclk1,
            AMDSMI_CLK_TYPE_SOC => m.current_socclk,
            _ => return Err(AMDSMI_STATUS_INVAL),
        });
        Ok(())
    })
}

/// Converts between AMD SMI's and ROCm SMI's frequency lists (the same layout).
fn freq_from(r: rsmi_frequencies_t) -> amdsmi_frequencies_t {
    amdsmi_frequencies_t {
        has_deep_sleep: r.has_deep_sleep,
        num_supported: r.num_supported,
        current: r.current,
        frequency: r.frequency,
    }
}

pub fn amdsmi_get_clk_freq(
    processor_handle: H,
    clk_type: amdsmi_clk_type_t::Type,
    f: Option<&mut amdsmi_frequencies_t>,
) -> A {
    use amdsmi_clk_type_t::*;
    run(|| {
        check_init()?;
        if matches!(
            clk_type,
            AMDSMI_CLK_TYPE_VCLK0 | AMDSMI_CLK_TYPE_VCLK1 | AMDSMI_CLK_TYPE_DCLK0 | AMDSMI_CLK_TYPE_DCLK1
        ) {
            let f = f.ok_or(AMDSMI_STATUS_INVAL)?;
            let m = table(processor_handle)?;
            let clk = match clk_type {
                AMDSMI_CLK_TYPE_VCLK0 => m.current_vclk0,
                AMDSMI_CLK_TYPE_VCLK1 => m.current_vclk1,
                AMDSMI_CLK_TYPE_DCLK0 => m.current_dclk0,
                _ => m.current_dclk1,
            };
            f.num_supported = 0;
            f.current = 0;
            f.frequency[0] = u64::MAX;
            if clk != u16::MAX {
                f.frequency[0] = u64::from(clk) * 1_000_000;
                f.num_supported = 1;
            }
            return Ok(());
        }
        let mut r = rsmi_frequencies_t::default();
        let present = f.is_some();
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_gpu_clk_freq_get(i, clk_type, present.then_some(&mut r))))?;
        if let Some(f) = f {
            *f = freq_from(r);
        }
        Ok(())
    })
}

pub fn amdsmi_set_clk_freq(processor_handle: H, clk_type: amdsmi_clk_type_t::Type, freq_bitmask: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_gpu_clk_freq_set(i, clk_type, freq_bitmask))
}

pub fn amdsmi_set_gpu_clk_range(
    processor_handle: H,
    minclkvalue: u64,
    maxclkvalue: u64,
    clk_type: amdsmi_clk_type_t::Type,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_clk_range_set(i, minclkvalue, maxclkvalue, clk_type))
}

pub fn amdsmi_set_gpu_clk_limit(
    processor_handle: H,
    clk_type: amdsmi_clk_type_t::Type,
    limit_type: amdsmi_clk_limit_type_t::Type,
    clk_value: u64,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_clk_extremum_set(i, limit_type, clk_value, clk_type))
}

pub fn amdsmi_set_gpu_od_clk_info(
    processor_handle: H,
    level: amdsmi_freq_ind_t::Type,
    clkvalue: u64,
    clk_type: amdsmi_clk_type_t::Type,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_od_clk_info_set(i, level, clkvalue, clk_type))
}

pub fn amdsmi_set_gpu_od_volt_info(processor_handle: H, vpoint: u32, clkvalue: u64, voltvalue: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_od_volt_info_set(i, vpoint, clkvalue, voltvalue))
}

pub fn amdsmi_get_gpu_od_volt_info(processor_handle: H, odv: Option<&mut amdsmi_od_volt_freq_data_t>) -> A {
    let present = odv.is_some();
    // SAFETY: plain integers.
    let mut r: rsmi_od_volt_freq_data_t = unsafe { std::mem::zeroed() };
    rs(processor_handle, |i| rsmi::rsmi_dev_od_volt_info_get(i, present.then_some(&mut r)))
}

pub fn amdsmi_get_gpu_od_volt_curve_regions(
    processor_handle: H,
    num_regions: Option<&mut u32>,
    buffer: Option<&mut amdsmi_freq_volt_region_t>,
) -> A {
    let (n, b) = (ptr(num_regions), ptr(buffer));
    // SAFETY: the caller's pointers, which ROCm SMI checks.
    rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_od_volt_curve_regions_get(i, n, b.cast()) })
}

pub fn amdsmi_get_gpu_perf_level(processor_handle: H, perf: Option<&mut amdsmi_dev_perf_level_t::Type>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_perf_level_get(i, perf))
}

pub fn amdsmi_set_gpu_perf_level(processor_handle: H, perf_lvl: amdsmi_dev_perf_level_t::Type) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_perf_level_set_v1(i, perf_lvl))
}

pub fn amdsmi_set_gpu_perf_determinism_mode(processor_handle: H, clkvalue: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_perf_determinism_mode_set(i, clkvalue))
}

pub fn amdsmi_get_gpu_overdrive_level(processor_handle: H, od: Option<&mut u32>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_overdrive_level_get(i, od))
}

pub fn amdsmi_get_gpu_mem_overdrive_level(processor_handle: H, od: Option<&mut u32>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_mem_overdrive_level_get(i, od))
}

pub fn amdsmi_set_gpu_overdrive_level(processor_handle: H, od: u32) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_overdrive_level_set_v1(i, od))
}

pub fn amdsmi_get_gpu_power_profile_presets(
    processor_handle: H,
    sensor_ind: u32,
    status: Option<&mut amdsmi_power_profile_status_t>,
) -> A {
    let present = status.is_some();
    let mut r = rsmi_power_profile_status_t::default();
    rs(processor_handle, |i| rsmi::rsmi_dev_power_profile_presets_get(i, sensor_ind, present.then_some(&mut r)))
}

pub fn amdsmi_set_gpu_power_profile(
    processor_handle: H,
    reserved: u32,
    profile: amdsmi_power_profile_preset_masks_t::Type,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_power_profile_set(i, reserved, profile))
}

pub fn amdsmi_get_temp_metric(
    processor_handle: H,
    sensor_type: amdsmi_temperature_type_t::Type,
    metric: amdsmi_temperature_metric_t::Type,
    temperature: Option<&mut i64>,
) -> A {
    run(|| {
        check_init()?;
        let t = temperature.ok_or(AMDSMI_STATUS_INVAL)?;
        if sensor_type == amdsmi_temperature_type_t::AMDSMI_TEMPERATURE_TYPE_PLX {
            *t = i64::from(table(processor_handle)?.temperature_vrsoc);
            return Ok(());
        }
        let s = rs(processor_handle, |i| rsmi::rsmi_dev_temp_metric_get(i, sensor_type, metric, Some(&mut *t)));
        *t /= 1000;
        ok(s)
    })
}

pub fn amdsmi_get_gpu_volt_metric(
    processor_handle: H,
    sensor_type: amdsmi_voltage_type_t::Type,
    metric: amdsmi_voltage_metric_t::Type,
    voltage: Option<&mut i64>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_volt_metric_get(i, sensor_type, metric, voltage))
}

pub fn amdsmi_get_gpu_fan_rpms(processor_handle: H, sensor_ind: u32, speed: Option<&mut i64>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_fan_rpms_get(i, sensor_ind, speed))
}

pub fn amdsmi_get_gpu_fan_speed(processor_handle: H, sensor_ind: u32, speed: Option<&mut i64>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_fan_speed_get(i, sensor_ind, speed))
}

pub fn amdsmi_get_gpu_fan_speed_max(processor_handle: H, sensor_ind: u32, max_speed: Option<&mut u64>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_fan_speed_max_get(i, sensor_ind, max_speed))
}

pub fn amdsmi_set_gpu_fan_speed(processor_handle: H, sensor_ind: u32, speed: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_fan_speed_set(i, sensor_ind, speed))
}

pub fn amdsmi_reset_gpu_fan(processor_handle: H, sensor_ind: u32) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_fan_reset(i, sensor_ind))
}

pub fn amdsmi_reset_gpu(processor_handle: H) -> A {
    rs(processor_handle, rsmi::rsmi_dev_gpu_reset)
}

/// Reloads the GPU driver (`rsmi_dev_amdgpu_driver_reload`, which unloads and loads amdgpu as root): NVML cannot
/// reload NVIDIA's.
pub fn amdsmi_gpu_driver_reload() -> A {
    run(|| {
        check_init()?;
        if !dev::root() {
            return Err(AMDSMI_STATUS_NO_PERM);
        }
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

/// The violation status: NVML's power and thermal violation times as the table's PPT and socket thermal
/// residencies, sampled twice 100 ms apart as AMD SMI samples the table.
pub fn amdsmi_get_violation_status(processor_handle: H, violation_status: Option<&mut amdsmi_violation_status_t>) -> A {
    run(|| {
        check_init()?;
        let v = violation_status.ok_or(AMDSMI_STATUS_INVAL)?;
        // SAFETY: all ones is "not supported" in every field.
        *v = unsafe {
            std::mem::transmute::<[u8; size_of::<amdsmi_violation_status_t>()], amdsmi_violation_status_t>([0xff; _])
        };
        v.reference_timestamp =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
        gpu(processor_handle)?;
        let a = table(processor_handle)?;
        std::thread::sleep(std::time::Duration::from_millis(100));
        let b = table(processor_handle)?;
        v.violation_timestamp = b.firmware_timestamp;
        v.acc_counter = b.accumulation_counter;
        v.acc_prochot_thrm = b.prochot_residency_acc;
        v.acc_ppt_pwr = b.ppt_residency_acc;
        v.acc_socket_thrm = b.socket_thm_residency_acc;
        v.acc_vr_thrm = b.vr_thm_residency_acc;
        v.acc_hbm_thrm = b.hbm_thm_residency_acc;
        v.acc_gfx_clk_below_host_limit = b.xcp_stats[0].gfx_below_host_limit_acc[0];
        let dc = b.accumulation_counter.wrapping_sub(a.accumulation_counter);
        let per = |x: u64, y: u64, per: &mut u64, active: &mut u8| {
            if (x != u64::MAX || y != u64::MAX) && y >= x && dc > 0 {
                *per = (y - x) * 100 / dc;
                *active = u8::from(*per > 0);
            }
        };
        per(a.prochot_residency_acc, b.prochot_residency_acc, &mut v.per_prochot_thrm, &mut v.active_prochot_thrm);
        per(a.ppt_residency_acc, b.ppt_residency_acc, &mut v.per_ppt_pwr, &mut v.active_ppt_pwr);
        per(a.socket_thm_residency_acc, b.socket_thm_residency_acc, &mut v.per_socket_thrm, &mut v.active_socket_thrm);
        per(a.vr_thm_residency_acc, b.vr_thm_residency_acc, &mut v.per_vr_thrm, &mut v.active_vr_thrm);
        per(a.hbm_thm_residency_acc, b.hbm_thm_residency_acc, &mut v.per_hbm_thrm, &mut v.active_hbm_thrm);
        Ok(())
    })
}

// ---- Memory --------------------------------------------------------------------------------------------------

pub fn amdsmi_get_gpu_memory_total(
    processor_handle: H,
    mem_type: amdsmi_memory_type_t::Type,
    total: Option<&mut u64>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_memory_total_get(i, mem_type, total))
}

pub fn amdsmi_get_gpu_memory_usage(
    processor_handle: H,
    mem_type: amdsmi_memory_type_t::Type,
    used: Option<&mut u64>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_memory_usage_get(i, mem_type, used))
}

pub fn amdsmi_get_gpu_memory_reserved_pages(
    processor_handle: H,
    num_pages: Option<&mut u32>,
    records: Option<&mut amdsmi_retired_page_record_t>,
) -> A {
    let (n, r) = (ptr(num_pages), ptr(records));
    // SAFETY: the caller's pointers; the records have ROCm SMI's layout.
    rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_memory_reserved_pages_get(i, n, r.cast()) })
}

/// The bad pages (`gpu_vram_bad_pages`): the pages the driver retired.
pub fn amdsmi_get_gpu_bad_page_info(
    processor_handle: H,
    num_pages: Option<&mut u32>,
    info: Option<&mut amdsmi_retired_page_record_t>,
) -> A {
    run(|| {
        check_init()?;
        let n = num_pages.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        let pages = rsmi::retired_pages(&d).map_err(map)?;
        let out = ptr(info);
        if out.is_null() {
            *n = pages.len() as u32;
            return Ok(());
        }
        let count = (*n as usize).min(pages.len());
        for (k, p) in pages.iter().take(count).enumerate() {
            // SAFETY: the caller passes `*n` records.
            unsafe {
                *out.add(k) = amdsmi_retired_page_record_t {
                    page_address: *p << 12,
                    page_size: 4096,
                    status: amdsmi_memory_page_status_t::AMDSMI_MEM_PAGE_STATUS_RESERVED,
                }
            };
        }
        *n = count as u32;
        Ok(())
    })
}

/// The bad page threshold (amdgpu's `bad_page_threshold` parameter): NVIDIA's driver has none.
pub fn amdsmi_get_gpu_bad_page_threshold(processor_handle: H, threshold: Option<&mut u32>) -> A {
    run(|| {
        check_init()?;
        threshold.ok_or(AMDSMI_STATUS_INVAL)?;
        gpu(processor_handle)?;
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

// ---- PCIe ----------------------------------------------------------------------------------------------------

pub fn amdsmi_get_pcie_info(processor_handle: H, info: Option<&mut amdsmi_pcie_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        // SAFETY: plain integers.
        *info = unsafe { std::mem::zeroed() };
        let (_, _, mg, mw) = rsmi::pcie_link(&d).map_err(|_| AMDSMI_STATUS_NOT_SUPPORTED)?;
        let s = &mut info.pcie_static;
        s.max_pcie_width = mw as u16;
        s.max_pcie_speed = dev::pcie_gen_rate(mg);
        s.pcie_interface_version = mg;
        s.slot_type = amdsmi_card_form_factor_t::AMDSMI_CARD_FORM_FACTOR_PCIE;
        let m = table(processor_handle)?;
        let p = &mut info.pcie_metric;
        p.pcie_width = m.pcie_link_width;
        p.pcie_speed = if m.pcie_link_speed == u16::MAX { u32::MAX } else { u32::from(m.pcie_link_speed) * 100 };
        p.pcie_bandwidth = if m.pcie_bandwidth_inst == u64::MAX { u32::MAX } else { m.pcie_bandwidth_inst as u32 };
        p.pcie_replay_count = m.pcie_replay_count_acc;
        p.pcie_l0_to_recovery_count = m.pcie_l0_to_recov_count_acc;
        p.pcie_replay_roll_over_count = m.pcie_replay_rover_count_acc;
        let wide = |x: u32| if x == u32::MAX { u64::MAX } else { u64::from(x) };
        p.pcie_nak_received_count = wide(m.pcie_nak_rcvd_count_acc);
        p.pcie_nak_sent_count = wide(m.pcie_nak_sent_count_acc);
        p.pcie_lc_perf_other_end_recovery_count = m.pcie_lc_perf_other_end_recovery;
        Ok(())
    })
}

pub fn amdsmi_get_gpu_pci_bandwidth(processor_handle: H, bandwidth: Option<&mut amdsmi_pcie_bandwidth_t>) -> A {
    let present = bandwidth.is_some();
    let mut r = rsmi_pcie_bandwidth_t::default();
    let s = rs(processor_handle, |i| rsmi::rsmi_dev_pci_bandwidth_get(i, present.then_some(&mut r)));
    if let (AMDSMI_STATUS_SUCCESS, Some(b)) = (s, bandwidth) {
        *b = amdsmi_pcie_bandwidth_t { transfer_rate: freq_from(r.transfer_rate), lanes: r.lanes };
    }
    s
}

pub fn amdsmi_set_gpu_pci_bandwidth(processor_handle: H, bw_bitmask: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_pci_bandwidth_set(i, bw_bitmask))
}

pub fn amdsmi_get_gpu_pci_throughput(
    processor_handle: H,
    sent: Option<&mut u64>,
    received: Option<&mut u64>,
    max_pkt_sz: Option<&mut u64>,
) -> A {
    let (s, r, m) = (ptr(sent), ptr(received), ptr(max_pkt_sz));
    // SAFETY: the caller's pointers.
    rs(processor_handle, |i| unsafe { rsmi::rsmi_dev_pci_throughput_get(i, s, r, m) })
}

pub fn amdsmi_get_gpu_pci_replay_counter(processor_handle: H, counter: Option<&mut u64>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_pci_replay_counter_get(i, counter))
}

pub fn amdsmi_get_gpu_topo_numa_affinity(processor_handle: H, numa_node: Option<&mut i32>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_topo_numa_affinity_get(i, numa_node))
}

pub fn amdsmi_topo_get_numa_node_number(processor_handle: H, numa_node: Option<&mut u32>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_topo_get_numa_node_number(i, numa_node))
}

pub fn amdsmi_get_cpu_affinity_with_scope(
    processor_handle: H,
    cpu_set_size: u32,
    cpu_set: Option<&mut u64>,
    scope: amdsmi_affinity_scope_t::Type,
) -> A {
    run(|| {
        check_init()?;
        let set = ptr(cpu_set);
        if processor_handle.is_null() || set.is_null() || cpu_set_size == 0 {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let d = gpu_dev(processor_handle)?;
        if d.numa_node() < 0 && scope == amdsmi_affinity_scope_t::AMDSMI_AFFINITY_SCOPE_NODE {
            return Err(AMDSMI_STATUS_NOT_FOUND);
        }
        if scope > amdsmi_affinity_scope_t::AMDSMI_AFFINITY_SCOPE_SOCKET {
            return Err(AMDSMI_STATUS_INPUT_OUT_OF_BOUNDS);
        }
        // SAFETY: the caller passes `cpu_set_size` words.
        let words = unsafe { std::slice::from_raw_parts_mut(set, cpu_set_size as usize) };
        words.fill(0);
        // NVML's scopes are AMD SMI's: the NUMA node (0) and the socket (1).
        crate::nv!(nvmlDeviceGetCpuAffinityWithinScope(d.handle, cpu_set_size, words.as_mut_ptr().cast(), scope))
            .map_err(|e| map(rsmi::status(e)))
    })
}

// ---- Topology ------------------------------------------------------------------------------------------------

/// The ROCm SMI indices of two GPUs (`get_gpu_device_from_handle` of each).
fn pair(src: H, dst: H) -> Result<(u32, u32), A> {
    Ok((gpu(src)?, gpu(dst)?))
}

pub fn amdsmi_topo_get_link_weight(processor_handle_src: H, processor_handle_dst: H, weight: Option<&mut u64>) -> A {
    run(|| {
        let (a, b) = pair(processor_handle_src, processor_handle_dst)?;
        ok(map(rsmi::rsmi_topo_get_link_weight(a, b, weight)))
    })
}

pub fn amdsmi_topo_get_link_type(
    processor_handle_src: H,
    processor_handle_dst: H,
    hops: Option<&mut u64>,
    type_: Option<&mut amdsmi_link_type_t::Type>,
) -> A {
    run(|| {
        let (a, b) = pair(processor_handle_src, processor_handle_dst)?;
        let mut t = 0;
        let present = type_.is_some();
        ok(map(rsmi::rsmi_topo_get_link_type(a, b, hops, present.then_some(&mut t))))?;
        if let Some(out) = type_ {
            *out = io_link_type(t);
        }
        Ok(())
    })
}

/// AMD SMI's link type of a KFD IO link type (`RSMI_IO_LINK_TYPE`).
fn io_link_type(t: RSMI_IO_LINK_TYPE) -> amdsmi_link_type_t::Type {
    match t {
        _RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_PCIEXPRESS => amdsmi_link_type_t::AMDSMI_LINK_TYPE_PCIE,
        _RSMI_IO_LINK_TYPE::RSMI_IOLINK_TYPE_XGMI => amdsmi_link_type_t::AMDSMI_LINK_TYPE_XGMI,
        _ => amdsmi_link_type_t::AMDSMI_LINK_TYPE_UNKNOWN,
    }
}

pub fn amdsmi_get_minmax_bandwidth_between_processors(
    processor_handle_src: H,
    processor_handle_dst: H,
    min_bandwidth: Option<&mut u64>,
    max_bandwidth: Option<&mut u64>,
) -> A {
    run(|| {
        let (a, b) = pair(processor_handle_src, processor_handle_dst)?;
        ok(map(rsmi::rsmi_minmax_bandwidth_get(a, b, min_bandwidth, max_bandwidth)))
    })
}

#[allow(non_snake_case)]
pub fn amdsmi_is_P2P_accessible(processor_handle_src: H, processor_handle_dst: H, accessible: Option<&mut bool>) -> A {
    run(|| {
        let (a, b) = pair(processor_handle_src, processor_handle_dst)?;
        ok(map(rsmi::rsmi_is_P2P_accessible(a, b, accessible)))
    })
}

/// The link between two GPUs and what peer access over it can do (`rsmi_topo_get_p2p_status` of the KFD IO link's
/// flags): NVML's peer read, write and atomics capabilities.
pub fn amdsmi_topo_get_p2p_status(
    processor_handle_src: H,
    processor_handle_dst: H,
    type_: Option<&mut amdsmi_link_type_t::Type>,
    cap: Option<&mut amdsmi_p2p_capability_t>,
) -> A {
    run(|| {
        check_init()?;
        let (a, b) = pair(processor_handle_src, processor_handle_dst)?;
        let (Some(t), Some(c)) = (type_, cap) else { return Err(AMDSMI_STATUS_INVAL) };
        if a == b {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let (da, db) = (rsmi::dev(a).map_err(map)?, rsmi::dev(b).map_err(map)?);
        *t = io_link_type(rsmi::link(&da, &db).0);
        let read = rsmi::p2p(&da, &db, nvml::P2P_CAPS_INDEX_READ);
        let write = rsmi::p2p(&da, &db, nvml::P2P_CAPS_INDEX_WRITE);
        let atomics = rsmi::p2p(&da, &db, nvml::P2P_CAPS_INDEX_ATOMICS);
        *c = amdsmi_p2p_capability_t {
            is_iolink_coherent: 0,
            is_iolink_atomics_32bit: u8::from(atomics),
            is_iolink_atomics_64bit: u8::from(atomics),
            is_iolink_dma: u8::from(read || write),
            is_iolink_bi_directional: u8::from(read && write),
        };
        Ok(())
    })
}

pub fn amdsmi_get_link_topology_nearest(
    processor_handle: H,
    link_type: amdsmi_link_type_t::Type,
    topology_nearest_info: Option<&mut amdsmi_topology_nearest_t>,
) -> A {
    run(|| {
        let info = topology_nearest_info.ok_or(AMDSMI_STATUS_INVAL)?;
        if link_type > amdsmi_link_type_t::AMDSMI_LINK_TYPE_UNKNOWN {
            return Err(AMDSMI_STATUS_INVAL);
        }
        check_init()?;
        let others: Vec<H> = state()
            .procs
            .iter()
            .filter(|p| p.kind == AMDSMI_PROCESSOR_TYPE_AMD_GPU)
            .map(|p| (&**p as *const Proc).cast_mut().cast())
            .filter(|h| *h != processor_handle)
            .collect();
        let mut found = Vec::new();
        for h in others {
            let mut acc = false;
            if amdsmi_is_P2P_accessible(processor_handle, h, Some(&mut acc)) != AMDSMI_STATUS_SUCCESS || !acc {
                continue;
            }
            let (mut hops, mut t, mut w) = (0, link_type, 0);
            if amdsmi_topo_get_link_type(processor_handle, h, Some(&mut hops), Some(&mut t)) != AMDSMI_STATUS_SUCCESS
                || t != link_type
            {
                continue;
            }
            if amdsmi_topo_get_link_weight(processor_handle, h, Some(&mut w)) != AMDSMI_STATUS_SUCCESS {
                continue;
            }
            found.push((hops, w, h));
        }
        found.sort_by_key(|x| (x.0, x.1));
        info.count = found.len() as u32;
        for (k, (_, _, h)) in found.iter().take(info.processor_list.len()).enumerate() {
            info.processor_list[k] = *h;
        }
        Ok(())
    })
}

// ---- XGMI ----------------------------------------------------------------------------------------------------

pub fn amdsmi_get_xgmi_info(processor_handle: H, info: Option<&mut amdsmi_xgmi_info_t>) -> A {
    run(|| {
        check_init()?;
        let info = info.ok_or(AMDSMI_STATUS_INVAL)?;
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_xgmi_hive_id_get(i, Some(&mut info.xgmi_hive_id))))
    })
}

pub fn amdsmi_gpu_xgmi_error_status(processor_handle: H, status: Option<&mut amdsmi_xgmi_status_t::Type>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_xgmi_error_status(i, status))
}

pub fn amdsmi_reset_gpu_xgmi_error(processor_handle: H) -> A {
    rs(processor_handle, rsmi::rsmi_dev_xgmi_error_reset)
}

pub fn amdsmi_get_gpu_xgmi_link_status(processor_handle: H, link_status: Option<&mut amdsmi_xgmi_link_status_t>) -> A {
    run(|| {
        check_init()?;
        use amdsmi_xgmi_link_status_type_t::*;
        let output = link_status.ok_or(AMDSMI_STATUS_INVAL)?;
        let device = gpu_dev(processor_handle)?;
        let mut status = [AMDSMI_XGMI_LINK_DISABLE; AMDSMI_MAX_NUM_XGMI_LINKS as usize];
        let mut links = 0;
        for link in 0..nvml::NVLINK_MAX_LINKS {
            let mut active = 0;
            match nv!(nvmlDeviceGetNvLinkState(device.handle, link, &mut active)) {
                Ok(()) => {
                    let state = status.get_mut(link as usize).ok_or(AMDSMI_STATUS_NOT_SUPPORTED)?;
                    *state = match active {
                        0 => AMDSMI_XGMI_LINK_DOWN,
                        1 => AMDSMI_XGMI_LINK_UP,
                        _ => return Err(AMDSMI_STATUS_UNEXPECTED_DATA),
                    };
                    links = link + 1;
                }
                Err(nvml::ERROR_INVALID_ARGUMENT | nvml::ERROR_NOT_SUPPORTED) => continue,
                Err(error) => return Err(map(rsmi::status(error))),
            }
        }
        if links == 0 {
            return Err(AMDSMI_STATUS_NOT_SUPPORTED);
        }
        output.total_links = links;
        output.status = status;
        Ok(())
    })
}

pub fn amdsmi_get_link_metrics(processor_handle: H, link_metrics: Option<&mut amdsmi_link_metrics_t>) -> A {
    run(|| {
        check_init()?;
        let l = link_metrics.ok_or(AMDSMI_STATUS_INVAL)?;
        for link in &mut l.links[..AMDSMI_MAX_NUM_XGMI_LINKS as usize] {
            link.max_bandwidth = u32::MAX;
        }
        let m = table(processor_handle)?;
        l.num_links = AMDSMI_MAX_NUM_XGMI_LINKS;
        for (k, link) in l.links[..AMDSMI_MAX_NUM_XGMI_LINKS as usize].iter_mut().enumerate() {
            link.bdf = amdsmi_bdf_t { as_uint: u64::MAX };
            link.read = m.xgmi_read_data_acc[k];
            link.write = m.xgmi_write_data_acc[k];
            link.link_type = amdsmi_link_type_t::AMDSMI_LINK_TYPE_XGMI;
            link.bit_rate = u32::from(m.xgmi_link_speed);
            if m.xgmi_link_speed != u16::MAX && m.xgmi_link_width != u16::MAX {
                link.max_bandwidth = u32::from(m.xgmi_link_speed) * u32::from(m.xgmi_link_width);
            }
        }
        Ok(())
    })
}

/// XGMI power-down policies (`xgmi_plpd`), SoC P-states (`soc_pstate`), process isolation and the cleaner shader
/// (`run_cleaner_shader`), and the PTL state and formats: amdgpu files NVIDIA's driver has no counterpart of.
fn gpu_feature_absent(processor_handle: H) -> A {
    run(|| {
        check_init()?;
        gpu(processor_handle)?;
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

/// The setter form: ROCm SMI checks root first.
fn gpu_setting_absent(processor_handle: H) -> A {
    run(|| {
        check_init()?;
        gpu(processor_handle)?;
        if !dev::root() {
            return Err(AMDSMI_STATUS_NO_PERM);
        }
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

pub fn amdsmi_get_xgmi_plpd(processor_handle: H, xgmi_plpd: Option<&mut amdsmi_dpm_policy_t>) -> A {
    if xgmi_plpd.is_none() {
        return run(|| {
            gpu(processor_handle)?;
            Err(AMDSMI_STATUS_INVAL)
        });
    }
    gpu_feature_absent(processor_handle)
}

pub fn amdsmi_set_xgmi_plpd(processor_handle: H, _policy_id: u32) -> A {
    gpu_setting_absent(processor_handle)
}

pub fn amdsmi_get_soc_pstate(processor_handle: H, policy: Option<&mut amdsmi_dpm_policy_t>) -> A {
    amdsmi_get_xgmi_plpd(processor_handle, policy)
}

pub fn amdsmi_set_soc_pstate(processor_handle: H, _policy_id: u32) -> A {
    gpu_setting_absent(processor_handle)
}

pub fn amdsmi_get_gpu_process_isolation(processor_handle: H, pisolate: Option<&mut u32>) -> A {
    if pisolate.is_none() {
        return run(|| {
            gpu(processor_handle)?;
            Err(AMDSMI_STATUS_INVAL)
        });
    }
    gpu_feature_absent(processor_handle)
}

pub fn amdsmi_set_gpu_process_isolation(processor_handle: H, _pisolate: u32) -> A {
    gpu_setting_absent(processor_handle)
}

pub fn amdsmi_clean_gpu_local_data(processor_handle: H) -> A {
    gpu_setting_absent(processor_handle)
}

pub fn amdsmi_get_gpu_ptl_state(processor_handle: H, enabled: Option<&mut bool>) -> A {
    if enabled.is_none() {
        return run(|| {
            gpu(processor_handle)?;
            Err(AMDSMI_STATUS_INVAL)
        });
    }
    gpu_feature_absent(processor_handle)
}

pub fn amdsmi_set_gpu_ptl_state(processor_handle: H, _enable: bool) -> A {
    gpu_setting_absent(processor_handle)
}

pub fn amdsmi_get_gpu_ptl_formats(
    processor_handle: H,
    data_format1: Option<&mut amdsmi_ptl_data_format_t::Type>,
    data_format2: Option<&mut amdsmi_ptl_data_format_t::Type>,
) -> A {
    let (Some(f1), Some(f2)) = (data_format1, data_format2) else { return AMDSMI_STATUS_ARG_PTR_NULL };
    *f1 = amdsmi_ptl_data_format_t::AMDSMI_PTL_DATA_FORMAT_INVALID;
    *f2 = amdsmi_ptl_data_format_t::AMDSMI_PTL_DATA_FORMAT_INVALID;
    let mut enabled = false;
    ok(amdsmi_get_gpu_ptl_state(processor_handle, Some(&mut enabled))).err().unwrap_or(AMDSMI_STATUS_NOT_SUPPORTED)
}

pub fn amdsmi_set_gpu_ptl_formats(
    processor_handle: H,
    data_format1: amdsmi_ptl_data_format_t::Type,
    data_format2: amdsmi_ptl_data_format_t::Type,
) -> A {
    let invalid = amdsmi_ptl_data_format_t::AMDSMI_PTL_DATA_FORMAT_INVALID;
    if data_format1 == invalid || data_format2 == invalid || data_format1 == data_format2 {
        return AMDSMI_STATUS_UNEXPECTED_DATA;
    }
    let mut enabled = false;
    ok(amdsmi_get_gpu_ptl_state(processor_handle, Some(&mut enabled))).err().unwrap_or(AMDSMI_STATUS_NOT_SUPPORTED)
}

/// The power management metrics and register tables (`pm_metrics`, `reg_state`): amdgpu files.
pub fn amdsmi_get_gpu_pm_metrics_info(
    processor_handle: H,
    pm_metrics: Option<&mut *mut amdsmi_name_value_t>,
    num_of_metrics: Option<&mut u32>,
) -> A {
    if pm_metrics.is_none() || num_of_metrics.is_none() {
        return run(|| {
            check_init()?;
            gpu(processor_handle)?;
            Err(AMDSMI_STATUS_INVAL)
        });
    }
    gpu_feature_absent(processor_handle)
}

pub fn amdsmi_get_gpu_reg_table_info(
    processor_handle: H,
    _reg_type: amdsmi_reg_type_t::Type,
    reg_metrics: Option<&mut *mut amdsmi_name_value_t>,
    num_of_metrics: Option<&mut u32>,
) -> A {
    amdsmi_get_gpu_pm_metrics_info(processor_handle, reg_metrics, num_of_metrics)
}

unsafe extern "C" {
    fn free(p: *mut c_void);
}

/// Frees what `amdsmi_get_gpu_pm_metrics_info` and `amdsmi_get_gpu_reg_table_info` returned (`free`).
pub unsafe fn amdsmi_free_name_value_pairs(p: *mut c_void) {
    // SAFETY: null or memory of `malloc` (the caller's).
    unsafe { free(p) }
}

// ---- RAS and ECC ---------------------------------------------------------------------------------------------

/// The blocks with RAS features on (`ras/features`): the memory's (UMC) when ECC is on.
fn enabled_blocks(d: &dev::Dev) -> Result<u64, A> {
    Ok(if rsmi::ecc_enabled(d).map_err(map)? { amdsmi_gpu_block_t::AMDSMI_GPU_BLOCK_UMC } else { 0 })
}

pub fn amdsmi_get_gpu_ras_block_features_enabled(
    processor_handle: H,
    block: amdsmi_gpu_block_t::Type,
    state_: Option<&mut amdsmi_ras_err_state_t::Type>,
) -> A {
    run(|| {
        check_init()?;
        let Some(s) = state_ else { return Err(AMDSMI_STATUS_INVAL) };
        if block > amdsmi_gpu_block_t::AMDSMI_GPU_BLOCK_LAST {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let d = gpu_dev(processor_handle)?;
        *s = if enabled_blocks(&d)? & block != 0 {
            amdsmi_ras_err_state_t::AMDSMI_RAS_ERR_STATE_ENABLED
        } else {
            amdsmi_ras_err_state_t::AMDSMI_RAS_ERR_STATE_DISABLED
        };
        Ok(())
    })
}

pub fn amdsmi_get_gpu_ecc_count(
    processor_handle: H,
    block: amdsmi_gpu_block_t::Type,
    ec: Option<&mut amdsmi_error_count_t>,
) -> A {
    run(|| {
        check_init()?;
        let ec = ec.ok_or(AMDSMI_STATUS_INVAL)?;
        let mut r = rsmi_error_count_t::default();
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_ecc_count_get(i, block, Some(&mut r))))?;
        ec.correctable_count = r.correctable_err;
        ec.uncorrectable_count = r.uncorrectable_err;
        ec.deferred_count = 0;
        Ok(())
    })
}

pub fn amdsmi_get_gpu_total_ecc_count(processor_handle: H, ec: Option<&mut amdsmi_error_count_t>) -> A {
    run(|| {
        check_init()?;
        let ec = ec.ok_or(AMDSMI_STATUS_INVAL)?;
        gpu(processor_handle)?;
        let mut block = amdsmi_gpu_block_t::AMDSMI_GPU_BLOCK_FIRST;
        while block <= amdsmi_gpu_block_t::AMDSMI_GPU_BLOCK_LAST {
            let mut s = 0;
            if amdsmi_get_gpu_ras_block_features_enabled(processor_handle, block, Some(&mut s)) == AMDSMI_STATUS_SUCCESS
                && s == amdsmi_ras_err_state_t::AMDSMI_RAS_ERR_STATE_ENABLED
            {
                let mut b = amdsmi_error_count_t::default();
                if amdsmi_get_gpu_ecc_count(processor_handle, block, Some(&mut b)) == AMDSMI_STATUS_SUCCESS {
                    ec.correctable_count += b.correctable_count;
                    ec.uncorrectable_count += b.uncorrectable_count;
                    ec.deferred_count += b.deferred_count;
                }
            }
            block *= 2;
        }
        Ok(())
    })
}

pub fn amdsmi_get_gpu_ecc_enabled(processor_handle: H, enabled_blocks_: Option<&mut u64>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_ecc_enabled_get(i, enabled_blocks_))
}

pub fn amdsmi_get_gpu_ecc_status(
    processor_handle: H,
    block: amdsmi_gpu_block_t::Type,
    state_: Option<&mut amdsmi_ras_err_state_t::Type>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_ecc_status_get(i, block, state_))
}

/// The RAS EEPROM's version and ECC schema (`ras/` files of amdgpu): NVIDIA's driver keeps no RAS EEPROM table.
pub fn amdsmi_get_gpu_ras_feature_info(processor_handle: H, ras_feature: Option<&mut amdsmi_ras_feature_t>) -> A {
    run(|| {
        check_init()?;
        ras_feature.ok_or(AMDSMI_STATUS_INVAL)?;
        gpu(processor_handle)?;
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

/// Validates the checksum of the persistent store that contains the GPU's ECC data.
pub fn amdsmi_gpu_validate_ras_eeprom(processor_handle: H) -> A {
    run(|| {
        let device = gpu_dev(processor_handle)?;
        let nvml_status = |status| match status {
            nvml::ERROR_CORRUPTED_INFOROM => AMDSMI_STATUS_CORRUPTED_EEPROM,
            status => map(rsmi::status(status)),
        };
        let mut version = [0 as c_char; 16];
        nv!(nvmlDeviceGetInforomVersion(device.handle, nvml::INFOROM_ECC, version.as_mut_ptr(), 16))
            .map_err(nvml_status)?;
        if version[0] == 0 {
            return Err(AMDSMI_STATUS_NOT_SUPPORTED);
        }
        nv!(nvmlDeviceValidateInforom(device.handle)).map_err(nvml_status)
    })
}

/// Gets whole CPER records from the GPU's error ring; the installed NVML must expose the CPER query.
pub unsafe fn amdsmi_get_gpu_cper_entries(
    processor_handle: H,
    severity_mask: u32,
    cper_data: *mut c_char,
    buf_size: Option<&mut u64>,
    cper_hdrs: *mut *mut amdsmi_cper_hdr_t,
    entry_count: Option<&mut u64>,
    cursor: Option<&mut u64>,
) -> A {
    run(|| {
        check_init()?;
        if !dev::root() {
            return Err(AMDSMI_STATUS_NO_PERM);
        }
        let device = gpu_dev(processor_handle)?;
        let mut buf_size = buf_size;
        let mut entry_count = entry_count;
        let byte_capacity = buf_size.as_deref_mut().map_or(0, std::mem::take);
        let entry_capacity = entry_count.as_deref_mut().map_or(0, std::mem::take);
        let (Some(buf_size), Some(entry_count), Some(cursor)) = (buf_size, entry_count, cursor) else {
            return Err(AMDSMI_STATUS_OUT_OF_RESOURCES);
        };
        if cper_data.is_null() || cper_hdrs.is_null() || byte_capacity == 0 || entry_capacity == 0 {
            return Err(AMDSMI_STATUS_OUT_OF_RESOURCES);
        }
        if byte_capacity > isize::MAX as u64
            || entry_capacity > (isize::MAX as usize / size_of::<*mut amdsmi_cper_hdr_t>()) as u64
        {
            return Err(AMDSMI_STATUS_UNEXPECTED_SIZE);
        }
        let snapshot = crate::cper::snapshot(&device)?;
        // SAFETY: the API requires the caller to supply separate writable output arrays of the given sizes.
        let data = unsafe { std::slice::from_raw_parts_mut(cper_data.cast(), byte_capacity as usize) };
        let headers = unsafe { std::slice::from_raw_parts_mut(cper_hdrs.cast(), entry_capacity as usize) };
        let (mut bytes, mut count) = (0, 0);
        let result = crate::cper::copy_records(&snapshot, severity_mask, data, headers, cursor, &mut bytes, &mut count);
        (*buf_size, *entry_count) = (bytes as u64, count as u64);
        result
    })
}

/// Counts AFIDs in a CPER record and writes as many as the caller's array can hold.
pub unsafe fn amdsmi_get_afids_from_cper(
    cper_buffer: *mut c_char,
    buf_size: u32,
    afids: *mut u64,
    num_afids: Option<&mut u32>,
) -> A {
    run(|| {
        check_init()?;
        if cper_buffer.is_null() || buf_size == 0 || afids.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let n = num_afids.ok_or(AMDSMI_STATUS_INVAL)?;
        if *n == 0 {
            return Err(AMDSMI_STATUS_INVAL);
        }
        // SAFETY: the caller supplies `buf_size` readable bytes. Finish decoding before writing to the output.
        let record = unsafe { std::slice::from_raw_parts(cper_buffer.cast::<u8>(), buf_size as usize) };
        let ids: Vec<_> = crate::cper::afids(record)?.collect();
        for (index, &id) in ids.iter().take(*n as usize).enumerate() {
            // SAFETY: `index` is within the caller's output capacity.
            unsafe { afids.add(index).write(id) };
        }
        *n = ids.len() as u32;
        Ok(())
    })
}

// ---- Processes -----------------------------------------------------------------------------------------------

/// The process's command name (`/proc/PID/comm`).
fn comm(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|s| s.trim().to_string()).unwrap_or_default()
}

pub fn amdsmi_get_gpu_process_list(
    processor_handle: H,
    max_processes: Option<&mut u32>,
    list: Option<&mut amdsmi_proc_info_t>,
) -> A {
    run(|| {
        check_init()?;
        let n = max_processes.ok_or(AMDSMI_STATUS_INVAL)?;
        let d = gpu_dev(processor_handle)?;
        let procs = rsmi::processes(&d);
        if *n == 0 || procs.is_empty() {
            *n = procs.len() as u32;
            return Ok(());
        }
        let out = ptr(list);
        if out.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let room = *n;
        for (k, p) in procs.iter().take(room as usize).enumerate() {
            // SAFETY: plain C arrays and integers.
            let mut e: amdsmi_proc_info_t = unsafe { std::mem::zeroed() };
            put(&mut e.name, &comm(p.pid));
            e.pid = p.pid;
            e.mem = p.vram;
            e.memory_usage.vram_mem = p.vram;
            // SAFETY: the caller passes `room` entries.
            unsafe { *out.add(k) = e };
        }
        *n = procs.len() as u32;
        if room >= procs.len() as u32 { Ok(()) } else { Err(AMDSMI_STATUS_OUT_OF_RESOURCES) }
    })
}

/// AMD SMI's process record of ROCm SMI's (the same offsets).
fn process(r: &rsmi_process_info_t) -> amdsmi_process_info_t {
    amdsmi_process_info_t {
        process_id: r.process_id,
        vram_usage: r.vram_usage,
        sdma_usage: r.sdma_usage,
        cu_occupancy: r.cu_occupancy,
        evicted_time: 0,
    }
}

pub unsafe fn amdsmi_get_gpu_compute_process_info(
    procs: Option<&mut amdsmi_process_info_t>,
    num_items: Option<&mut u32>,
) -> A {
    run(|| {
        check_init()?;
        let n = num_items.ok_or(AMDSMI_STATUS_INVAL)?;
        let out = ptr(procs);
        let mut tmp: Vec<rsmi_process_info_t> = vec![rsmi_process_info_t::default(); *n as usize];
        let buf = if out.is_null() { std::ptr::null_mut() } else { tmp.as_mut_ptr() };
        // SAFETY: `buf` holds `*n` records or is null.
        let s = map(unsafe { rsmi::rsmi_compute_process_info_get(buf, n) });
        if !out.is_null() {
            for (k, r) in tmp.iter().take(*n as usize).enumerate() {
                // SAFETY: the caller passes room for the original `*n` records, at least the new `*n`.
                unsafe { *out.add(k) = process(r) };
            }
        }
        ok(s)
    })
}

pub fn amdsmi_get_gpu_compute_process_info_by_pid(pid: u32, proc_: Option<&mut amdsmi_process_info_t>) -> A {
    run(|| {
        check_init()?;
        let p = proc_.ok_or(AMDSMI_STATUS_INVAL)?;
        let mut r = rsmi_process_info_t::default();
        ok(map(rsmi::rsmi_compute_process_info_by_pid_get(pid, Some(&mut r))))?;
        *p = process(&r);
        Ok(())
    })
}

pub unsafe fn amdsmi_get_gpu_compute_process_gpus(
    pid: u32,
    dv_indices: Option<&mut u32>,
    num_devices: Option<&mut u32>,
) -> A {
    run(|| {
        check_init()?;
        let (d, n) = (ptr(dv_indices), ptr(num_devices));
        if d.is_null() || n.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        // SAFETY: checked non-null; the caller's.
        ok(map(unsafe { rsmi::rsmi_compute_process_gpus_get(pid, d, n) }))
    })
}

// ---- Events and counters -------------------------------------------------------------------------------------

pub fn amdsmi_init_gpu_event_notification(processor_handle: H) -> A {
    rs(processor_handle, rsmi::rsmi_event_notification_init)
}

pub fn amdsmi_set_gpu_event_notification_mask(processor_handle: H, mask: u64) -> A {
    rs(processor_handle, |i| rsmi::rsmi_event_notification_mask_set(i, mask))
}

pub fn amdsmi_stop_gpu_event_notification(processor_handle: H) -> A {
    rs(processor_handle, rsmi::rsmi_event_notification_stop)
}

pub unsafe fn amdsmi_get_gpu_event_notification(
    timeout_ms: c_int,
    num_elem: Option<&mut u32>,
    data: Option<&mut amdsmi_evt_notification_data_t>,
) -> A {
    run(|| {
        check_init()?;
        let out = ptr(data);
        let Some(n) = num_elem else { return Err(AMDSMI_STATUS_INVAL) };
        if out.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let mut r = vec![rsmi_evt_notification_data_t { dv_ind: 0, event: 0, message: [0; 96] }; (*n).max(1) as usize];
        // SAFETY: `r` holds `*n` records.
        ok(map(unsafe { rsmi::rsmi_event_notification_get(timeout_ms, n, r.as_mut_ptr()) }))?;
        let handles: Vec<(u32, H)> = state()
            .procs
            .iter()
            .filter(|p| p.kind == AMDSMI_PROCESSOR_TYPE_AMD_GPU)
            .map(|p| (p.index, (&**p as *const Proc).cast_mut().cast()))
            .collect();
        for (k, e) in r.iter().take(*n as usize).enumerate() {
            // SAFETY: the caller passes `*n` records.
            let o = unsafe { &mut *out.add(k) };
            o.event = e.event;
            o.message = [0; 256];
            for (dst, src) in o.message.iter_mut().zip(e.message.iter().take_while(|c| **c != 0)) {
                *dst = *src;
            }
            o.processor_handle = handles.iter().find(|h| h.0 == e.dv_ind).map(|h| h.1).ok_or(AMDSMI_STATUS_INVAL)?;
        }
        Ok(())
    })
}

pub fn amdsmi_gpu_counter_group_supported(processor_handle: H, group: amdsmi_event_group_t::Type) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_counter_group_supported(i, group))
}

pub fn amdsmi_gpu_create_counter(
    processor_handle: H,
    type_: amdsmi_event_type_t::Type,
    evnt_handle: Option<&mut amdsmi_event_handle_t>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_counter_create(i, type_, evnt_handle))
}

pub fn amdsmi_gpu_destroy_counter(evnt_handle: amdsmi_event_handle_t) -> A {
    run(|| {
        check_init()?;
        ok(map(rsmi::rsmi_dev_counter_destroy(evnt_handle)))
    })
}

pub fn amdsmi_gpu_control_counter(
    evt_handle: amdsmi_event_handle_t,
    cmd: amdsmi_counter_command_t::Type,
    cmd_args: *mut c_void,
) -> A {
    run(|| {
        check_init()?;
        ok(map(rsmi::rsmi_counter_control(evt_handle, cmd, cmd_args)))
    })
}

pub fn amdsmi_gpu_read_counter(evt_handle: amdsmi_event_handle_t, value: Option<&mut amdsmi_counter_value_t>) -> A {
    run(|| {
        check_init()?;
        let present = value.is_some();
        let mut r = rsmi_counter_value_t::default();
        ok(map(rsmi::rsmi_counter_read(evt_handle, present.then_some(&mut r))))
    })
}

pub fn amdsmi_get_gpu_available_counters(
    processor_handle: H,
    grp: amdsmi_event_group_t::Type,
    available: Option<&mut u32>,
) -> A {
    rs(processor_handle, |i| rsmi::rsmi_counter_available_counters_get(i, grp, available))
}

// ---- Partitions ----------------------------------------------------------------------------------------------

pub fn amdsmi_get_gpu_compute_partition(processor_handle: H, compute_partition: Option<&mut c_char>, len: u32) -> A {
    run(|| {
        check_init()?;
        let p = ptr(compute_partition);
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_compute_partition_get(i, p, len)))
    })
}

pub fn amdsmi_set_gpu_compute_partition(
    processor_handle: H,
    compute_partition: amdsmi_compute_partition_type_t::Type,
) -> A {
    run(|| {
        check_init()?;
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_compute_partition_set(i, compute_partition)))
    })
}

pub fn amdsmi_get_gpu_memory_partition(processor_handle: H, memory_partition: Option<&mut c_char>, len: u32) -> A {
    run(|| {
        check_init()?;
        let p = ptr(memory_partition);
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_memory_partition_get(i, p, len)))
    })
}

pub fn amdsmi_set_gpu_memory_partition(
    processor_handle: H,
    memory_partition: amdsmi_memory_partition_type_t::Type,
) -> A {
    use amdsmi_memory_partition_type_t::*;
    run(|| {
        check_init()?;
        if !matches!(
            memory_partition,
            AMDSMI_MEMORY_PARTITION_UNKNOWN
                | AMDSMI_MEMORY_PARTITION_NPS1
                | AMDSMI_MEMORY_PARTITION_NPS2
                | AMDSMI_MEMORY_PARTITION_NPS4
                | AMDSMI_MEMORY_PARTITION_NPS8
        ) || memory_partition == AMDSMI_MEMORY_PARTITION_UNKNOWN
        {
            return Err(AMDSMI_STATUS_INVAL);
        }
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_memory_partition_set(i, memory_partition)))
    })
}

pub fn amdsmi_set_gpu_memory_partition_mode(processor_handle: H, mode: amdsmi_memory_partition_type_t::Type) -> A {
    run(|| {
        check_init()?;
        ok(amdsmi_set_gpu_memory_partition(processor_handle, mode))
    })
}

pub fn amdsmi_get_gpu_memory_partition_config(
    processor_handle: H,
    config: Option<&mut amdsmi_memory_partition_config_t>,
) -> A {
    run(|| {
        check_init()?;
        let c = config.ok_or(AMDSMI_STATUS_INVAL)?;
        // SAFETY: plain integers; all zeros is no capability, unknown mode, no ranges.
        c.partition_caps = unsafe { std::mem::zeroed() };
        c.mp_mode = amdsmi_memory_partition_type_t::AMDSMI_MEMORY_PARTITION_UNKNOWN;
        c.num_numa_ranges = 0;
        let mut cur = [0 as c_char; 5];
        ok(amdsmi_get_gpu_memory_partition(processor_handle, Some(&mut cur[0]), 5))
    })
}

pub fn amdsmi_get_gpu_accelerator_partition_profile(
    processor_handle: H,
    profile: Option<&mut amdsmi_accelerator_partition_profile_t>,
    partition_id: Option<&mut u32>,
) -> A {
    run(|| {
        check_init()?;
        let (Some(p), Some(id)) = (profile, partition_id) else { return Err(AMDSMI_STATUS_INVAL) };
        p.num_partitions = u32::MAX;
        p.profile_type = amdsmi_accelerator_partition_type_t::AMDSMI_ACCELERATOR_PARTITION_INVALID;
        *id = 0;
        p.profile_index = u32::MAX;
        p.num_resources = 0;
        // SAFETY: as above.
        p.memory_caps = unsafe { std::mem::zeroed() };
        let mut cur = [0 as c_char; 16];
        let compute = amdsmi_get_gpu_compute_partition(processor_handle, Some(&mut cur[0]), 16);
        if let Ok(m) = table(processor_handle)
            && m.num_partition != u16::MAX
        {
            p.num_partitions = u32::from(m.num_partition);
        }
        let mut part = 0;
        if rs(processor_handle, |i| rsmi::rsmi_dev_partition_id_get(i, Some(&mut part))) == AMDSMI_STATUS_SUCCESS {
            *id = part;
        }
        ok(compute)
    })
}

pub fn amdsmi_get_gpu_accelerator_partition_profile_config(
    processor_handle: H,
    profile_config: Option<&mut amdsmi_accelerator_partition_profile_config_t>,
) -> A {
    run(|| {
        check_init()?;
        if !dev::root() {
            return Err(AMDSMI_STATUS_NO_PERM);
        }
        let c = profile_config.ok_or(AMDSMI_STATUS_INVAL)?;
        c.default_profile_index = 0;
        c.num_profiles = 0;
        c.num_resource_profiles = 0;
        // The partition capabilities (`available_compute_partition`): none.
        let mut caps = [0 as c_char; 30];
        ok(rs(processor_handle, |i| rsmi::rsmi_dev_compute_partition_get(i, caps.as_mut_ptr(), 30)))
    })
}

pub fn amdsmi_set_gpu_accelerator_partition_profile(processor_handle: H, profile_index: u32) -> A {
    run(|| {
        check_init()?;
        // SAFETY: plain integers.
        let mut config: amdsmi_accelerator_partition_profile_config_t = unsafe { std::mem::zeroed() };
        ok(amdsmi_get_gpu_accelerator_partition_profile_config(processor_handle, Some(&mut config)))?;
        if profile_index >= config.num_profiles {
            return Err(AMDSMI_STATUS_INVAL);
        }
        let t = config.profiles[profile_index as usize].profile_type;
        ok(amdsmi_set_gpu_compute_partition(processor_handle, t))
    })
}

pub fn amdsmi_get_gpu_xcd_counter(processor_handle: H, xcd_count: Option<&mut u16>) -> A {
    rs(processor_handle, |i| rsmi::rsmi_dev_metrics_xcd_counter_get(i, xcd_count))
}

/// The node (board) of an OAM GPU with power management (`board/npm_status`): a GPU without an OAM ID has none.
pub fn amdsmi_get_node_handle(processor_handle: H, node_handle: Option<&mut amdsmi_node_handle>) -> A {
    run(|| {
        check_init()?;
        node_handle.ok_or(AMDSMI_STATUS_INVAL)?;
        // SAFETY: plain C arrays and integers.
        let mut asic: amdsmi_asic_info_t = unsafe { std::mem::zeroed() };
        ok(amdsmi_get_gpu_asic_info(processor_handle, Some(&mut asic)))?;
        if asic.oam_id != 0 {
            return Err(AMDSMI_STATUS_NOT_SUPPORTED);
        }
        Err(AMDSMI_STATUS_NOT_SUPPORTED)
    })
}

/// A node's power management: no node handle is ever given out, so any is invalid.
pub fn amdsmi_get_npm_info(node_handle: amdsmi_node_handle, _info: Option<&mut amdsmi_npm_info_t>) -> A {
    run(|| {
        check_init()?;
        let _ = node_handle;
        Err(AMDSMI_STATUS_INVAL)
    })
}

// ---- Status strings ------------------------------------------------------------------------------------------

/// `amdsmi_status_code_to_string`'s strings.
fn status_str(s: A) -> Option<&'static CStr> {
    Some(match s {
        AMDSMI_STATUS_SUCCESS => c"AMDSMI_STATUS_SUCCESS: Call succeeded.",
        AMDSMI_STATUS_INVAL => c"AMDSMI_STATUS_INVAL: Invalid parameters.",
        AMDSMI_STATUS_NOT_SUPPORTED => c"AMDSMI_STATUS_NOT_SUPPORTED: Command not supported.",
        AMDSMI_STATUS_NOT_YET_IMPLEMENTED => c"AMDSMI_STATUS_NOT_YET_IMPLEMENTED:  Not implemented yet.",
        AMDSMI_STATUS_FAIL_LOAD_MODULE => c"AMDSMI_STATUS_FAIL_LOAD_MODULE: Fail to load lib module.",
        AMDSMI_STATUS_FAIL_LOAD_SYMBOL => c"AMDSMI_STATUS_FAIL_LOAD_SYMBOL: Fail to load symbol.",
        AMDSMI_STATUS_DRM_ERROR => c"AMDSMI_STATUS_DRM_ERROR: Error when calling libdrm function.",
        AMDSMI_STATUS_API_FAILED => c"AMDSMI_STATUS_API_FAILED: API call failed.",
        AMDSMI_STATUS_RETRY => c"AMDSMI_STATUS_RETRY: Retry operation.",
        AMDSMI_STATUS_NO_PERM => c"AMDSMI_STATUS_NO_PERM: Permission Denied.",
        AMDSMI_STATUS_INTERRUPT => c"AMDSMI_STATUS_INTERRUPT: An interrupt occurred during execution of function.",
        AMDSMI_STATUS_IO => c"AMDSMI_STATUS_IO: I/O Error.",
        AMDSMI_STATUS_ADDRESS_FAULT => c"AMDSMI_STATUS_ADDRESS_FAULT: Bad address.",
        AMDSMI_STATUS_FILE_ERROR => c"AMDSMI_STATUS_FILE_ERROR: Problem accessing a file.",
        AMDSMI_STATUS_OUT_OF_RESOURCES => c"AMDSMI_STATUS_OUT_OF_RESOURCES: Not enough memory.",
        AMDSMI_STATUS_INTERNAL_EXCEPTION => c"AMDSMI_STATUS_INTERNAL_EXCEPTION: An internal exception was caught.",
        AMDSMI_STATUS_INPUT_OUT_OF_BOUNDS => {
            c"AMDSMI_STATUS_INPUT_OUT_OF_BOUNDS: The provided input is out of allowable or safe range."
        }
        AMDSMI_STATUS_INIT_ERROR => {
            c"AMDSMI_STATUS_INIT_ERROR: An error occurred when initializing internal data structures."
        }
        AMDSMI_STATUS_REFCOUNT_OVERFLOW => {
            c"AMDSMI_STATUS_REFCOUNT_OVERFLOW: An internal reference counter exceeded INT32_MAX."
        }
        AMDSMI_STATUS_DIRECTORY_NOT_FOUND => {
            c"AMDSMI_STATUS_DIRECTORY_NOT_FOUND: Error when a directory is not found, maps to ENOTDIR."
        }
        AMDSMI_STATUS_BUSY => c"AMDSMI_STATUS_BUSY: Processor busy.",
        AMDSMI_STATUS_NOT_FOUND => c"AMDSMI_STATUS_NOT_FOUND: Processor Not found.",
        AMDSMI_STATUS_NOT_INIT => c"AMDSMI_STATUS_NOT_INIT: Processor not initialized.",
        AMDSMI_STATUS_NO_SLOT => c"AMDSMI_STATUS_NO_SLOT: No more free slot.",
        AMDSMI_STATUS_DRIVER_NOT_LOADED => c"AMDSMI_STATUS_DRIVER_NOT_LOADED: Processor driver not loaded.",
        AMDSMI_STATUS_NO_DATA => c"AMDSMI_STATUS_NO_DATA: No data was found for a given input.",
        AMDSMI_STATUS_INSUFFICIENT_SIZE => {
            c"AMDSMI_STATUS_INSUFFICIENT_SIZE: Not enough resources were available for the operation."
        }
        AMDSMI_STATUS_UNEXPECTED_SIZE => c"AMDSMI_STATUS_UNEXPECTED_SIZE: An unexpected amount of data was read.",
        AMDSMI_STATUS_UNEXPECTED_DATA => {
            c"AMDSMI_STATUS_UNEXPECTED_DATA: The data read or provided to function is not what was expected."
        }
        AMDSMI_STATUS_NON_AMD_CPU => c"AMDSMI_STATUS_NON_AMD_CPU: System has different cpu than AMD.",
        AMDSMI_STATUS_NO_ENERGY_DRV => c"AMDSMI_STATUS_NO_ENERGY_DRV: Energy driver not found.",
        AMDSMI_STATUS_NO_MSR_DRV => c"AMDSMI_STATUS_NO_MSR_DRV: MSR driver not found.",
        AMDSMI_STATUS_NO_HSMP_DRV => c"AMDSMI_STATUS_NO_HSMP_DRV: HSMP driver not found.",
        AMDSMI_STATUS_NO_HSMP_SUP => c"AMDSMI_STATUS_NO_HSMP_SUP: HSMP not supported.",
        AMDSMI_STATUS_NO_HSMP_MSG_SUP => c"AMDSMI_STATUS_NO_HSMP_MSG_SUP: HSMP message/feature not supported.",
        AMDSMI_STATUS_HSMP_TIMEOUT => c"AMDSMI_STATUS_HSMP_TIMEOUT: HSMP message timed out.",
        AMDSMI_STATUS_NO_DRV => c"AMDSMI_STATUS_NO_DRV: No Energy and HSMP driver present.",
        AMDSMI_STATUS_FILE_NOT_FOUND => c"AMDSMI_STATUS_FILE_NOT_FOUND: file or directory not found.",
        AMDSMI_STATUS_ARG_PTR_NULL => c"AMDSMI_STATUS_ARG_PTR_NULL: Parsed argument is invalid.",
        AMDSMI_STATUS_AMDGPU_RESTART_ERR => c"AMDSMI_STATUS_AMDGPU_RESTART_ERR: AMDGPU restart failed.",
        AMDSMI_STATUS_SETTING_UNAVAILABLE => c"AMDSMI_STATUS_SETTING_UNAVAILABLE: Setting is not available.",
        AMDSMI_STATUS_CORRUPTED_EEPROM => c"AMDSMI_STATUS_CORRUPTED_EEPROM: EEPROM is corrupted.",
        AMDSMI_STATUS_MAP_ERROR => c"AMDSMI_STATUS_MAP_ERROR: The internal library error did not map to a status code.",
        AMDSMI_STATUS_UNKNOWN_ERROR => c"AMDSMI_STATUS_UNKNOWN_ERROR: An unknown error occurred.",
        _ => return None,
    })
}

pub fn amdsmi_status_code_to_string(status: A, status_string: Option<&mut *const c_char>) -> A {
    let Some(out) = status_string else { return AMDSMI_STATUS_INVAL };
    match status_str(status) {
        Some(s) => {
            *out = s.as_ptr();
            AMDSMI_STATUS_SUCCESS
        }
        None => {
            *out = c"An unknown error occurred".as_ptr();
            AMDSMI_STATUS_UNKNOWN_ERROR
        }
    }
}

pub fn amdsmi_get_esmi_err_msg(status: A, status_string: Option<&mut *const c_char>) -> A {
    match ESMI.iter().find(|x| x.0 == status) {
        Some((_, mapped, msg)) => {
            if let Some(out) = status_string {
                *out = msg.as_ptr();
            }
            *mapped
        }
        None => AMDSMI_STATUS_SUCCESS,
    }
}

// ---- CPUs (E-SMI) --------------------------------------------------------------------------------------------

/// A CPU query of a processor: `AMDSMI_CHECK_INIT`, the handle (`amdsmi_get_processor_info`), then E-SMI's failure.
fn cpu(processor_handle: H) -> A {
    run(|| {
        check_init()?;
        if processor_handle.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        processor(processor_handle)?;
        Err(esmi_failure())
    })
}

/// A CPU query of the system: `AMDSMI_CHECK_INIT`, then E-SMI's failure.
fn cpu_system() -> A {
    run(|| {
        check_init()?;
        Err(esmi_failure())
    })
}

macro_rules! cpu_queries {
    ($($name:ident($($arg:ident: $t:ty),*);)*) => {$(
        pub fn $name(processor_handle: H, $($arg: $t),*) -> A {
            $(let _ = $arg;)*
            cpu(processor_handle)
        }
    )*};
}

cpu_queries! {
    amdsmi_cpu_apb_disable(pstate: u8);
    amdsmi_cpu_apb_enable();
    amdsmi_first_online_core_on_cpu_socket(pcore_ind: Option<&mut u32>);
    amdsmi_get_cpu_cclk_limit(cclk: Option<&mut u32>);
    amdsmi_get_cpu_core_boostlimit(pboostlimit: Option<&mut u32>);
    amdsmi_get_cpu_core_current_freq_limit(freq: Option<&mut u32>);
    amdsmi_get_cpu_core_energy(penergy: Option<&mut u64>);
    amdsmi_get_cpu_current_io_bandwidth(link: amdsmi_link_id_bw_type_t, io_bw: Option<&mut u32>);
    amdsmi_get_cpu_current_xgmi_bw(link: amdsmi_link_id_bw_type_t, xgmi_bw: Option<&mut u32>);
    amdsmi_get_cpu_ddr_bw(ddr_bw: Option<&mut amdsmi_ddr_bw_metrics_t>);
    amdsmi_get_cpu_dimm_power_consumption(dimm_addr: u8, dimm_pow: Option<&mut amdsmi_dimm_power_t>);
    amdsmi_get_cpu_dimm_temp_range_and_refresh_rate(dimm_addr: u8, rate: Option<&mut amdsmi_temp_range_refresh_rate_t>);
    amdsmi_get_cpu_dimm_thermal_sensor(dimm_addr: u8, dimm_temp: Option<&mut amdsmi_dimm_thermal_t>);
    amdsmi_get_cpu_fclk_mclk(fclk: Option<&mut u32>, mclk: Option<&mut u32>);
    amdsmi_get_cpu_hsmp_driver_version(amdsmi_hsmp_driver_ver: Option<&mut amdsmi_hsmp_driver_version_t>);
    amdsmi_get_cpu_hsmp_proto_ver(proto_ver: Option<&mut u32>);
    amdsmi_get_cpu_prochot_status(prochot: Option<&mut u32>);
    amdsmi_get_cpu_pwr_svi_telemetry_all_rails(power: Option<&mut u32>);
    amdsmi_get_cpu_smu_fw_version(amdsmi_smu_fw: Option<&mut amdsmi_smu_fw_version_t>);
    amdsmi_get_cpu_socket_c0_residency(pc0_residency: Option<&mut u32>);
    amdsmi_get_cpu_socket_current_active_freq_limit(freq: Option<&mut u16>, src_type: Option<&mut *mut c_char>);
    amdsmi_get_cpu_socket_energy(penergy: Option<&mut u64>);
    amdsmi_get_cpu_socket_freq_range(fmax: Option<&mut u16>, fmin: Option<&mut u16>);
    amdsmi_get_cpu_socket_lclk_dpm_level(nbio_id: u8, nbio: Option<&mut amdsmi_dpm_level_t>);
    amdsmi_get_cpu_socket_power(ppower: Option<&mut u32>);
    amdsmi_get_cpu_socket_power_cap(pcap: Option<&mut u32>);
    amdsmi_get_cpu_socket_power_cap_max(pmax: Option<&mut u32>);
    amdsmi_get_cpu_socket_temperature(ptmon: Option<&mut u32>);
    amdsmi_get_hsmp_metrics_table(metrics_table: Option<&mut amdsmi_hsmp_metrics_table_t>);
    amdsmi_get_hsmp_metrics_table_version(metrics_version: Option<&mut u32>);
    amdsmi_set_cpu_core_boostlimit(boostlimit: u32);
    amdsmi_set_cpu_df_pstate_range(max_pstate: u8, min_pstate: u8);
    amdsmi_set_cpu_gmi3_link_width_range(min_link_width: u8, max_link_width: u8);
    amdsmi_set_cpu_pcie_link_rate(rate_ctrl: u8, prev_mode: Option<&mut u8>);
    amdsmi_set_cpu_pwr_efficiency_mode(mode: u8);
    amdsmi_set_cpu_socket_boostlimit(boostlimit: u32);
    amdsmi_set_cpu_socket_lclk_dpm_level(nbio_id: u8, min: u8, max: u8);
    amdsmi_set_cpu_socket_power_cap(pcap: u32);
    amdsmi_set_cpu_xgmi_width(min: u8, max: u8);
}

pub fn amdsmi_get_cpu_family(_cpu_family: Option<&mut u32>) -> A {
    cpu_system()
}

pub fn amdsmi_get_cpu_model(_cpu_model: Option<&mut u32>) -> A {
    cpu_system()
}

pub fn amdsmi_get_threads_per_core(_threads_per_core: Option<&mut u32>) -> A {
    cpu_system()
}

/// The CPUs' physical package ids (`/sys/devices/system/cpu/cpuN/topology/physical_package_id`), one per CPU.
fn cpu_packages() -> Option<Vec<u32>> {
    let dir = std::fs::read_dir("/sys/devices/system/cpu/").ok()?;
    Some(
        dir.flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("cpu"))
            .filter_map(|e| std::fs::read_to_string(e.path().join("topology/physical_package_id")).ok())
            .filter_map(|s| s.trim().parse().ok())
            .collect(),
    )
}

/// The sockets (`get_sys_num_of_cpu_sockets`): the distinct package ids; needs no initialization.
pub fn amdsmi_get_cpu_socket_count(sock_count: Option<&mut u32>) -> A {
    let Some(p) = cpu_packages() else { return AMDSMI_STATUS_API_FAILED };
    let n = p.iter().collect::<std::collections::BTreeSet<_>>().len() as u32;
    match sock_count {
        Some(c) => {
            *c = n;
            AMDSMI_STATUS_SUCCESS
        }
        None => AMDSMI_STATUS_INVAL,
    }
}

/// The CPUs of a socket (`get_sys_cpu_cores_per_socket`: the CPUs of the package read last).
pub fn amdsmi_get_cpu_cores_per_socket(_sock_count: u32, soc_info: Option<&mut amdsmi_sock_info_t>) -> A {
    let Some(p) = cpu_packages() else { return AMDSMI_STATUS_FILE_ERROR };
    let Some(last) = p.last() else { return AMDSMI_STATUS_NO_DATA };
    let Some(info) = soc_info else { return AMDSMI_STATUS_INVAL };
    info.cores_per_socket = p.iter().filter(|x| *x == last).count() as u32;
    AMDSMI_STATUS_SUCCESS
}

/// The processors of a type in every socket (none for CPUs without E-SMI).
fn handles_of(kind: processor_type_t, count: Option<&mut u32>, handles: Option<&mut H>) -> A {
    run(|| {
        check_init()?;
        let n = count.ok_or(AMDSMI_STATUS_INVAL)?;
        let all: Vec<H> =
            state().procs.iter().filter(|p| p.kind == kind).map(|p| (&**p as *const Proc).cast_mut().cast()).collect();
        *n = all.len() as u32;
        let out = ptr(handles);
        if !out.is_null() {
            for (k, h) in all.iter().enumerate() {
                // SAFETY: the caller passes room for the processors.
                unsafe { *out.add(k) = *h };
            }
        }
        Ok(())
    })
}

pub fn amdsmi_get_cpu_handles(cpu_count: Option<&mut u32>, processor_handles: Option<&mut H>) -> A {
    handles_of(AMDSMI_PROCESSOR_TYPE_AMD_CPU, cpu_count, processor_handles)
}

pub fn amdsmi_get_cpucore_handles(cores_count: Option<&mut u32>, processor_handles: Option<&mut H>) -> A {
    handles_of(AMDSMI_PROCESSOR_TYPE_AMD_CPU_CORE, cores_count, processor_handles)
}

/// The model name of the processor's CPU in `/proc/cpuinfo` (`get_cpu_model_name`).
pub fn amdsmi_get_cpu_model_name(processor_handle: H, cpu_info: Option<&mut amdsmi_cpu_info_t>) -> A {
    run(|| {
        if processor_handle.is_null() {
            return Err(AMDSMI_STATUS_INVAL);
        }
        check_init()?;
        let (_, index) = processor(processor_handle)?;
        let text = std::fs::read_to_string("/proc/cpuinfo").map_err(|_| AMDSMI_STATUS_FILE_ERROR)?;
        let (mut cur, mut name) = (None, None);
        for line in text.lines() {
            let value = line.split_once(':').map(|x| x.1.trim());
            if line.starts_with("processor") {
                cur = value.and_then(|v| v.parse::<u32>().ok());
            }
            if line.starts_with("model name") && cur == Some(index) {
                name = value.map(str::to_string);
            }
        }
        let name = name.ok_or(AMDSMI_STATUS_NO_DATA)?;
        let info = cpu_info.ok_or(AMDSMI_STATUS_INVAL)?;
        put(&mut info.model_name, &name);
        Ok(())
    })
}
