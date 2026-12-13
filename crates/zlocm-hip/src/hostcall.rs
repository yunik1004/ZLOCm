//! The host side of what device code asks of the host, as AMD's runtime serves it: hostcalls (ROCm device
//! library's `__ockl_hostcall_internal`, `hidden_hostcall_buffer`) for printf, device malloc's memory requests and
//! host function calls (CLR's `devhostcall.cpp`, `devhcmessages.cpp`, `devhcprintf.cpp`), and the device malloc
//! heap (`hidden_heap_v1`, CLR's `HiddenHeapAlloc` / `HiddenHeapInit`).
//!
//! A hostcall buffer lives in memory that the host and device reach coherently: a device wave pops a packet from
//! the buffer's free stack, fills its header and payload, pushes it on the ready stack and spins until the host
//! clears its READY bit, then reads its result and returns the packet. CLR takes the whole ready stack with an
//! atomic exchange; NVIDIA GPUs on PCIe make no device atomic atomic with respect to the host, so the listener
//! here never writes the ready stack: every push links to the top before it, so the packets pushed since the
//! listener last looked are those from the top down to the top it saw then, and a packet stays linked until the
//! listener clears its READY bit (only then does the wave return it to the free stack).

use crate::imp::ctx;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};
use zlocm_cuda::{Driver, MemAccessDesc, MemAllocationProp, MemLocation};
use zlocm_hip_sys::*;

const SERVICE_FUNCTION_CALL: u32 = 1;
const SERVICE_PRINTF: u32 = 2;
const SERVICE_DEVMEM: u32 = 3;

/// The device's view of a hostcall buffer (ockl's `buffer_t`, CLR's `HostcallBuffer`).
#[repr(C)]
struct Buffer {
    headers: *mut Header,
    payloads: *mut Payload,
    doorbell: u64,
    free_stack: u64,
    ready_stack: AtomicU64,
    index_mask: u64,
}

/// A packet header (ockl's `header_t`).
#[repr(C)]
struct Header {
    next: AtomicU64,
    activemask: u64,
    service: u32,
    control: AtomicU32,
}

/// A packet payload: 8 values for each lane of a wave.
#[repr(C)]
struct Payload {
    slots: [[u64; 8]; 64],
}

/// The doorbell, an HSA signal (`amd_signal_t`) the device adds 1 to after each push; it has no event mailbox, so
/// the device raises no interrupt.
#[repr(C, align(64))]
struct Signal {
    kind: i64,
    value: AtomicU64,
    event_mailbox_ptr: u64,
    event_id: u32,
    reserved1: u32,
    start_ts: u64,
    end_ts: u64,
    reserved2: u64,
    reserved3: [u32; 2],
}

/// `AMD_SIGNAL_KIND_USER`; `SIGNAL_INIT` (devhostcall.hpp).
const SIGNAL_KIND_USER: i64 = 1;
const SIGNAL_INIT: u64 = 1;

/// A hostcall buffer and what the listener knows of it.
struct Hostcall {
    buffer: *mut Buffer,
    device: c_int,
    /// The top of the ready stack when the listener last looked.
    seen: u64,
}

// SAFETY: the buffer is live for the process; only the listener reads it on the host.
unsafe impl Send for Hostcall {}

/// The hostcall buffers by device, made on a kernel's first launch that takes one.
static BUFFERS: Mutex<Vec<(c_int, u64)>> = Mutex::new(Vec::new());
/// The buffers the listener serves.
static SERVED: Mutex<Vec<Hostcall>> = Mutex::new(Vec::new());

/// The device address of `device`'s hostcall buffer, made (and the listener started) on first use. As CLR's
/// `getOrCreateHostcallBuffer`, it has a packet for every wave the device can hold at once.
pub fn buffer(device: c_int) -> Result<u64, hipError_t> {
    let mut all = BUFFERS.lock().unwrap();
    if let Some(&(_, b)) = all.iter().find(|(d, _)| *d == device) {
        return Ok(b);
    }
    let d = ctx::bind()?;
    let sms = ctx::attribute(device, zlocm_cuda::attr::MULTIPROCESSOR_COUNT)?;
    let threads = ctx::attribute(device, zlocm_cuda::attr::MAX_THREADS_PER_MULTIPROCESSOR)?;
    // Each wave is one warp.
    let packets = (sms.max(1) * (threads / 32).max(2)) as usize;
    let headers_at = 128usize;
    let payloads_at = (headers_at + packets * size_of::<Header>()).next_multiple_of(64);
    let size = payloads_at + packets * size_of::<Payload>();
    let _relaxed = ctx::RelaxedCapture::new(d);
    let (base, device_ptr) = allocate_buffer(d, device, size)?;
    // SAFETY: `size` bytes of fresh host-accessible memory, laid out as above.
    unsafe {
        std::ptr::write_bytes(base, 0, size);
        let delta = device_ptr.wrapping_sub(base as u64);
        let signal = base.add(64) as *mut Signal;
        (*signal).kind = SIGNAL_KIND_USER;
        (*signal).value.store(SIGNAL_INIT, Ordering::Relaxed);
        let headers = base.add(headers_at) as *mut Header;
        // As CLR's `HostcallBuffer::initialize`: index 0 with tag 1 heads the free stack's tail, so no tagged
        // pointer is 0.
        let index_mask = packets.next_power_of_two() as u64 - 1;
        let mut next = index_mask + 1;
        (*headers).next.store(0, Ordering::Relaxed);
        for k in 1..packets {
            (*headers.add(k)).next.store(next, Ordering::Relaxed);
            next = k as u64;
        }
        let buffer = base as *mut Buffer;
        buffer.write(Buffer {
            headers: (headers as u64).wrapping_add(delta) as *mut Header,
            payloads: (base.add(payloads_at) as u64).wrapping_add(delta) as *mut Payload,
            doorbell: (signal as u64).wrapping_add(delta),
            free_stack: next,
            ready_stack: AtomicU64::new(0),
            index_mask,
        });
        SERVED.lock().unwrap().push(Hostcall { buffer, device, seen: 0 });
        all.push((device, device_ptr));
        listen();
        Ok(device_ptr)
    }
}

/// Allocates memory the device can access with system-scope atomics.
fn allocate_buffer(d: &Driver, device: c_int, size: usize) -> Result<(*mut u8, u64), hipError_t> {
    if ctx::attribute(device, zlocm_cuda::attr::HOST_NATIVE_ATOMIC_SUPPORTED)? != 0 {
        let mut host = std::ptr::null_mut();
        // SAFETY: portable mapped host memory, with its device address written to `device_ptr`.
        unsafe {
            ctx::check((d.cuMemHostAlloc)(&mut host, size, 0x1 | 0x2))?;
            let mut device_ptr = 0;
            if let Err(error) = ctx::check((d.cuMemHostGetDevicePointer_v2)(&mut device_ptr, host, 0)) {
                (d.cuMemFreeHost)(host);
                return Err(error);
            }
            return Ok((host.cast(), device_ptr));
        }
    }

    let mut p = 0;
    // SAFETY: managed memory attached globally is accessible to the host and the device.
    ctx::check(unsafe { (d.cuMemAllocManaged)(&mut p, size, 1) })?;
    if let Err(error) = crate::imp::memory::coherent_host(d, p, size) {
        // SAFETY: this allocation has yet to be published.
        unsafe { (d.cuMemFree_v2)(p) };
        return Err(error);
    }
    Ok((p as *mut u8, p))
}

/// Starts the listener thread, once.
fn listen() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new().name("zlocm hostcall".into()).spawn(|| {
            let mut idle = std::time::Duration::from_micros(10);
            loop {
                let served = SERVED.lock().unwrap().iter_mut().fold(false, |any, h| h.serve() | any);
                if served {
                    idle = std::time::Duration::from_micros(10);
                } else {
                    std::thread::sleep(idle);
                    idle = (idle * 2).min(std::time::Duration::from_millis(1));
                }
            }
        });
    });
}

impl Hostcall {
    /// Serves the packets pushed since the last call, latest first as CLR's `processPackets`; whether there were
    /// any.
    fn serve(&mut self) -> bool {
        // SAFETY: the buffer is live and laid out by `buffer`; the device writes only the parts of a
        // packet it owns, and a packet on the ready stack is the listener's until its READY bit is cleared.
        unsafe {
            let b = &*self.buffer;
            let top = b.ready_stack.load(Ordering::Acquire);
            if top == self.seen {
                return false;
            }
            let base = self.buffer as *mut u8;
            let headers = base.add(b.headers as usize - device_base(self.buffer)) as *mut Header;
            let payloads = base.add(b.payloads as usize - device_base(self.buffer)) as *mut Payload;
            let mut pending = Vec::new();
            let mut p = top;
            while p != self.seen && p != 0 {
                pending.push(p);
                p = (*headers.add((p & b.index_mask) as usize)).next.load(Ordering::Acquire);
            }
            self.seen = top;
            for p in pending {
                let header = &*headers.add((p & b.index_mask) as usize);
                let payload = &mut *payloads.add((p & b.index_mask) as usize);
                let mut active = header.activemask;
                while active != 0 {
                    let lane = active.trailing_zeros() as usize;
                    active &= active - 1;
                    handle(self.device, header.service, &mut payload.slots[lane]);
                }
                let control = header.control.load(Ordering::Relaxed);
                header.control.store(control & !1, Ordering::Release);
            }
            true
        }
    }
}

/// The device address of a buffer's host memory, which the buffer's pointers are made of.
fn device_base(buffer: *mut Buffer) -> usize {
    // SAFETY: the doorbell is 64 bytes into the buffer's memory, at its device address.
    unsafe { (*buffer).doorbell as usize - 64 }
}

/// Serves one lane's request, writing its result over its payload (CLR's `handlePayload`).
fn handle(device: c_int, service: u32, payload: &mut [u64; 8]) {
    match service {
        SERVICE_FUNCTION_CALL => {
            let mut output = [0u64; 2];
            // SAFETY: the device asked for this host function, with ockl's signature for it.
            let f: extern "C" fn(*mut u64, *const u64) = unsafe { std::mem::transmute(payload[0] as usize) };
            f(output.as_mut_ptr(), payload[1..].as_ptr());
            payload[..2].copy_from_slice(&output);
        }
        SERVICE_PRINTF => {
            if !messages().lock().unwrap().handle(payload) {
                fatal(&format!("Hostcall: invalid request for service \"{service}\"."));
            }
        }
        SERVICE_DEVMEM => {
            if payload[0] == 0 && payload[1] == 0 {
                fatal("Both payloads cannot be 0");
            }
            if payload[0] != 0 {
                if !devmem_free(device, payload[0]) {
                    eprintln!("zlocm: Hostcall: Unknown pointer {:#x} in devmem service", payload[0]);
                }
            } else {
                payload[0] = devmem_alloc(device, payload[1]).unwrap_or(0);
            }
        }
        _ => fatal(&format!("Hostcall: no handler found for service ID {service}")),
    }
}

/// CLR's `guarantee`: a fatal error.
fn fatal(message: &str) -> ! {
    eprintln!("zlocm: {message}");
    std::process::abort()
}

/// The devmem allocations and the ranges available for reuse.
#[derive(Default)]
struct DevmemState {
    live: HashMap<u64, u64>,
    /// The arena's free ranges (address, size), by address: device memory mapped once and never unmapped.
    free: Vec<(u64, u64)>,
}

static DEVMEM: LazyLock<Mutex<HashMap<c_int, DevmemState>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

const SLAB: u64 = 2 << 20;
/// The least the arena grows by.
const ARENA_GROWTH: u64 = 64 << 20;

/// Device memory for device malloc, as CLR's devmem service allocates it: 2 MiB slabs at 2 MiB-aligned
/// addresses, other sizes 4 KiB-aligned (ockl tells its large allocations by that alignment). The wave that asked
/// spins until it is answered, with other waves of its kernel and of others running, so nothing here may wait for
/// the device: other sizes come from an arena of VMM memory mapped once (CUDA's stream-ordered allocator can make
/// a stream synchronization wait for the device's running kernels, and `cuMemFree` synchronizes the device).
/// `None` when there is no memory, which the device sees as a null pointer.
fn devmem_alloc(device: c_int, size: u64) -> Option<u64> {
    let d = ctx::initialized().ok()?;
    let c = ctx::primary(d, device).ok()?;
    // SAFETY: the listener thread works in the primary context of the buffers' device.
    unsafe { (d.cuCtxSetCurrent)(c) };
    let mut all = DEVMEM.lock().unwrap();
    let state = all.entry(device).or_default();
    let alignment = if size == SLAB { SLAB } else { 4096 };
    let size = size.max(1).checked_next_multiple_of(4096)?;
    let start = match take_range(&mut state.free, size, alignment) {
        Some(at) => at,
        None => {
            let grow = size.checked_next_multiple_of(SLAB)?.max(ARENA_GROWTH);
            let (at, _) = aligned(d, device, grow as usize, SLAB as usize).ok()?;
            give_back(&mut state.free, at, grow);
            take_range(&mut state.free, size, alignment)?
        }
    };
    state.live.insert(start, size);
    Some(start)
}

/// Takes the first range that fits the requested size and alignment.
fn take_range(free: &mut Vec<(u64, u64)>, size: u64, alignment: u64) -> Option<u64> {
    let (index, at) = free.iter().enumerate().find_map(|(i, &(start, len))| {
        let at = start.next_multiple_of(alignment);
        (size <= (start + len).saturating_sub(at)).then_some((i, at))
    })?;
    let (start, len) = free.remove(index);
    if at > start {
        give_back(free, start, at - start);
    }
    let end = at + size;
    if end < start + len {
        give_back(free, end, start + len - end);
    }
    Some(at)
}

/// Returns a range to the arena's free ranges, merged with its neighbours.
fn give_back(free: &mut Vec<(u64, u64)>, at: u64, size: u64) {
    let k = free.partition_point(|&(a, _)| a < at);
    free.insert(k, (at, size));
    if k + 1 < free.len() && free[k].0 + free[k].1 == free[k + 1].0 {
        free[k].1 += free[k + 1].1;
        free.remove(k + 1);
    }
    if k > 0 && free[k - 1].0 + free[k - 1].1 == free[k].0 {
        free[k - 1].1 += free[k].1;
        free.remove(k);
    }
}

/// Frees a devmem allocation; false for an address it did not make.
fn devmem_free(device: c_int, at: u64) -> bool {
    let mut all = DEVMEM.lock().unwrap();
    let Some(state) = all.get_mut(&device) else { return false };
    let Some(size) = state.live.remove(&at) else { return false };
    give_back(&mut state.free, at, size);
    true
}

/// `size` bytes of `device` memory at an address aligned to `align` (both multiples of 2 MiB): its address and
/// physical handle.
fn aligned(d: &Driver, device: c_int, size: usize, align: usize) -> Result<(u64, u64), hipError_t> {
    let location = MemLocation { kind: 1, id: device };
    let prop = MemAllocationProp {
        kind: 1,
        requested_handle_types: 0,
        location,
        win32_handle_meta_data: std::ptr::null_mut(),
        compression_type: 0,
        gpu_direct_rdma_capable: 0,
        usage: 0,
        reserved: [0; 4],
    };
    let mut h = 0;
    let mut at = 0;
    // SAFETY: plain VMM calls on fresh handles and ranges; on failure what was made is released.
    unsafe {
        ctx::check((d.cuMemCreate)(&mut h, size, &prop, 0))?;
        if let Err(e) = ctx::check((d.cuMemAddressReserve)(&mut at, size, align, 0, 0)) {
            (d.cuMemRelease)(h);
            return Err(e);
        }
        let access = MemAccessDesc { location, flags: 3 };
        let r = match (d.cuMemMap)(at, size, 0, h, 0) {
            zlocm_cuda::CUDA_SUCCESS => {
                let r = (d.cuMemSetAccess)(at, size, &access, 1);
                if r != zlocm_cuda::CUDA_SUCCESS {
                    (d.cuMemUnmap)(at, size);
                }
                r
            }
            r => r,
        };
        if r != zlocm_cuda::CUDA_SUCCESS {
            (d.cuMemAddressFree)(at, size);
            (d.cuMemRelease)(h);
            return Err(ctx::hip(r));
        }
    }
    Ok((at, h))
}

/// The heap device malloc starts from: `hipLimitMallocHeapSize`, 8 MiB unless set (CLR's `HIP_INITIAL_DM_SIZE`).
static INITIAL_HEAP: Mutex<Vec<(c_int, usize)>> = Mutex::new(Vec::new());
/// The heaps by device: (device, heap address).
static HEAPS: Mutex<Vec<(c_int, u64)>> = Mutex::new(Vec::new());

const DEFAULT_INITIAL_HEAP: usize = 8 << 20;
/// The size of ockl's `heap_t` area (CLR's `HeapBufferSize`), and the offset in it of `initial_slabs`,
/// `initial_slabs_end` and `initial_slabs_start` (ockl's `dm.cl`: 5 arrays of 16 128-byte counters, then 16 x 256
/// 24-byte `sdata_t`).
const HEAP_BYTES: usize = 128 << 10;
const INITIAL_SLABS_AT: usize = 5 * 16 * 128 + 16 * 256 * 24;

/// `device`'s initial heap size (`hipDeviceGetLimit(hipLimitMallocHeapSize)`).
pub fn initial_heap(device: c_int) -> usize {
    INITIAL_HEAP.lock().unwrap().iter().find(|(d, _)| *d == device).map_or(DEFAULT_INITIAL_HEAP, |&(_, s)| s)
}

/// Sets `device`'s initial heap size, as CLR's `UpdateInitialHeapSize`: not as large as the device's memory. Once
/// the heap is made, it no longer changes it.
pub fn set_initial_heap(device: c_int, size: usize) -> Result<(), hipError_t> {
    let d = ctx::initialized()?;
    let mut total = 0;
    ctx::check(unsafe { (d.cuDeviceTotalMem_v2)(&mut total, device) })?;
    if size >= total {
        return Err(hipErrorInvalidValue);
    }
    let mut all = INITIAL_HEAP.lock().unwrap();
    all.retain(|(dev, _)| *dev != device);
    all.push((device, size));
    Ok(())
}

/// The address of `device`'s malloc heap, made on first use as CLR's `HiddenHeapAlloc` and `HiddenHeapInit` (with
/// ockl's `__ockl_dm_init_v1`) make it: ockl's heap state zeroed, and the initial heap (rounded up to 2 MiB
/// slabs) handed to it.
pub fn heap(device: c_int) -> Result<u64, hipError_t> {
    let mut heaps = HEAPS.lock().unwrap();
    if let Some(&(_, h)) = heaps.iter().find(|(d, _)| *d == device) {
        return Ok(h);
    }
    let d = ctx::bind()?;
    let _relaxed = ctx::RelaxedCapture::new(d);
    // Map an arena before the first kernel can request memory from it.
    {
        let mut all = DEVMEM.lock().unwrap();
        let state = all.entry(device).or_default();
        if state.free.is_empty() {
            let (base, _) = aligned(d, device, ARENA_GROWTH as usize, SLAB as usize)?;
            state.free.push((base, ARENA_GROWTH));
        }
    }
    let initial = initial_heap(device).next_multiple_of(SLAB as usize);
    let slabs = if initial == 0 { 0 } else { aligned(d, device, initial, SLAB as usize)?.0 };
    let mut at = 0;
    ctx::check(unsafe { (d.cuMemAlloc_v2)(&mut at, HEAP_BYTES) })?;
    let mut state = vec![0u8; HEAP_BYTES];
    let fields = [slabs, slabs + initial as u64, slabs];
    for (k, v) in fields.iter().enumerate() {
        state[INITIAL_SLABS_AT + 8 * k..INITIAL_SLABS_AT + 8 * k + 8].copy_from_slice(&v.to_le_bytes());
    }
    // SAFETY: copies the heap state into the fresh allocation.
    ctx::check(unsafe { (d.cuMemcpy)(at, state.as_ptr() as u64, HEAP_BYTES) })?;
    heaps.push((device, at));
    Ok(at)
}

/// printf messages being put together, as CLR's `MessageHandler`.
#[derive(Default)]
struct Messages {
    slots: Vec<Option<Vec<u64>>>,
    free: Vec<usize>,
}

fn messages() -> &'static Mutex<Messages> {
    static M: OnceLock<Mutex<Messages>> = OnceLock::new();
    M.get_or_init(Mutex::default)
}

impl Messages {
    /// Appends a hostcall's payload to its message (descriptor in `payload[0]`: BEGIN bit 0, END bit 1, length
    /// bits 5-7, message id from bit 8) and prints the message at its end; false for a message it does not know.
    fn handle(&mut self, payload: &mut [u64; 8]) -> bool {
        let mut desc = payload[0];
        let id = if desc & 1 != 0 {
            let id = self.free.pop().unwrap_or_else(|| {
                self.slots.push(None);
                self.slots.len() - 1
            });
            self.slots[id] = Some(Vec::new());
            desc = (desc & !1 & 0xff) | (id as u64) << 8;
            payload[0] = desc;
            id
        } else {
            (desc >> 8) as usize
        };
        let Some(Some(message)) = self.slots.get_mut(id) else { return false };
        let len = ((desc >> 5) & 7) as usize;
        message.extend_from_slice(&payload[1..1 + len.min(7)]);
        if desc & 2 == 0 {
            return true;
        }
        let message = self.slots[id].take().unwrap_or_default();
        payload[0] = printf(&message) as u64;
        self.free.push(id);
        true
    }
}

unsafe extern "C" {
    static stdout: *mut c_void;
    static stderr: *mut c_void;
    fn fprintf(stream: *mut c_void, format: *const c_char, ...) -> c_int;
}

/// Prints a printf message (a control word, bit 0 for stderr; the format, padded to 8 bytes; the arguments, a
/// string padded to 8 bytes, anything else in one value) as CLR's `handlePrintf`: each piece of the format with
/// the C library's printf. Its result, or -1 for an unknown control word.
pub fn printf(message: &[u64]) -> i64 {
    let Some((&control, rest)) = message.split_first() else { return -1 };
    if control & !1 != 0 {
        return -1;
    }
    // SAFETY: the C library's standard streams.
    let stream = unsafe { if control & 1 != 0 { stderr } else { stdout } };
    format(stream, rest) as i64
}

/// The bytes of `values` up to the first NUL (all of them if none).
fn c_string(values: &[u64]) -> Vec<u8> {
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end].to_vec()
}

/// CLR's `format`: the format string, then its pieces with the arguments that follow it; the characters
/// written, or a negative error.
fn format(stream: *mut c_void, values: &[u64]) -> c_int {
    let fmt = c_string(values);
    let mut args = &values[((fmt.len() + 8) / 8).min(values.len())..];
    let mut count: c_int = 0;
    // Prints a piece; false once printing failed.
    let out = |count: &mut c_int, spec: &[u8], args: &[Arg]| {
        let r = print(stream, spec, args);
        *count = if r < 0 { r } else { *count + r };
        *count >= 0
    };
    let mut point = 0;
    loop {
        let mark = point;
        let Some(pct) = fmt[point..].iter().position(|&c| c == b'%').map(|p| p + point) else {
            out(&mut count, b"%s", &[Arg::Str(&fmt[mark..])]);
            return count;
        };
        if !out(&mut count, b"%.*s", &[Arg::Int((pct - mark) as u64), Arg::Str(&fmt[mark..])]) {
            return count;
        }
        point = pct + 1;
        if fmt.get(point) == Some(&b'%') {
            if !out(&mut count, b"%%", &[]) {
                return count;
            }
            point += 1;
            continue;
        }
        if args.is_empty() {
            return count;
        }
        let Some(conv) = fmt[point..].iter().position(|c| b"diouxXfFeEgGaAcspn".contains(c)) else {
            return count;
        };
        point += conv + 1;
        let spec = &fmt[pct..point];
        let stars = spec.iter().filter(|&&c| c == b'*').count();
        // Too many stars or too few arguments for them: undefined, so the rest is dropped as CLR does.
        if stars > 2 || args.len() < stars + 1 {
            return count;
        }
        let mut a: Vec<Arg> = args[..stars].iter().map(|&v| Arg::Int(v)).collect();
        let value = &args[stars..];
        let string;
        let before = count;
        let used = match spec[spec.len() - 1] {
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                a.push(Arg::Float(f64::from_bits(value[0])));
                None
            }
            b's' => {
                string = c_string(value);
                a.push(Arg::Str(&string));
                Some(0)
            }
            b'n' => {
                args = &args[stars + 1..];
                continue;
            }
            _ => {
                a.push(Arg::Int(value[0]));
                None
            }
        };
        if !out(&mut count, spec, &a) {
            return count;
        }
        // A string takes, as CLR counts it, the characters printed for it plus a NUL, in 8-byte words.
        let words = used.map_or(1, |_| ((count - before + 1) as usize).div_ceil(8));
        args = &args[(stars + words).min(args.len())..];
    }
}

/// A printf argument.
enum Arg<'a> {
    Int(u64),
    Float(f64),
    Str(&'a [u8]),
}

/// The C library's fprintf of one piece: `spec` with up to two star values and its argument.
fn print(stream: *mut c_void, spec: &[u8], args: &[Arg]) -> c_int {
    let Ok(spec) = std::ffi::CString::new(spec) else { return -1 };
    let strings: Vec<std::ffi::CString> = args
        .iter()
        .filter_map(|a| match a {
            Arg::Str(s) => {
                let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
                Some(std::ffi::CString::new(&s[..end]).unwrap_or_default())
            }
            _ => None,
        })
        .collect();
    let s = strings.first().map_or(std::ptr::null(), |s| s.as_ptr());
    let f = spec.as_ptr();
    // SAFETY: fprintf with a format of one conversion (and its stars) and arguments of the types it reads, passed
    // as CLR passes them (integers as 64-bit values).
    unsafe {
        match args {
            [] => fprintf(stream, f),
            [Arg::Str(_)] => fprintf(stream, f, s),
            [Arg::Int(v)] => fprintf(stream, f, *v),
            [Arg::Float(v)] => fprintf(stream, f, *v),
            [Arg::Int(a), Arg::Str(_)] => fprintf(stream, f, *a, s),
            [Arg::Int(a), Arg::Int(v)] => fprintf(stream, f, *a, *v),
            [Arg::Int(a), Arg::Float(v)] => fprintf(stream, f, *a, *v),
            [Arg::Int(a), Arg::Int(b), Arg::Str(_)] => fprintf(stream, f, *a, *b, s),
            [Arg::Int(a), Arg::Int(b), Arg::Int(v)] => fprintf(stream, f, *a, *b, *v),
            [Arg::Int(a), Arg::Int(b), Arg::Float(v)] => fprintf(stream, f, *a, *b, *v),
            _ => -1,
        }
    }
}
