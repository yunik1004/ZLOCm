//! Drop-in `librccl.so.1` over NVIDIA's NCCL. RCCL is NCCL's API for HIP: the same functions, values and
//! structures (RCCL 2.27's `ncclConfig_t` is NCCL 2.27's, which later NCCLs take by its `size` and `version`), with
//! `hipStream_t` for `cudaStream_t`. Under zlocm a HIP stream is a CUDA stream, device pointers are CUDA's and a
//! HIP device is the CUDA device of the same number, in its primary context, so most functions are NCCL's, called
//! with the same arguments (`forward!`). Those NCCL lacks, or has only in late versions, are made of NCCL's
//! (all-to-all, gather and scatter of grouped sends and receives, all-reduce with bias as NCCL's all-reduce and a
//! kernel adding the bias, `bias`); RCCL's own that RCCL 2.27 no longer runs (MSCCL's entry points, the tuning
//! query `rcclGetAlgoInfo`) do what its release build does.
//!
//! NCCL is loaded on first use: from `ZLOCM_NCCL`, else from the NVIDIA wheel beside the Python package this
//! library was loaded from (`site-packages/nvidia/nccl/lib`, for torch's `torch/lib/librccl.so`: `pip install
//! nvidia-nccl-cu13`), else `libnccl.so.2` from the loader's path. Each function NCCL lacks is reported once
//! (`ZLOCM_LOG`, as in libamdhip64) and returns `ncclInvalidUsage`.
#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;

pub mod bias;

pub type ncclResult_t = c_int;
pub type ncclComm_t = *mut c_void;
/// `hipStream_t`, which is a `cudaStream_t` under zlocm.
pub type Stream = *mut c_void;

/// `ncclUniqueId`, which the communicator constructors take by value.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UniqueId {
    pub internal: [c_char; 128],
}

/// `ncclResult_t` values. RCCL's end at `IN_PROGRESS`: NCCL's later ones (`ncclTimeout`) are reported as
/// `INTERNAL_ERROR`.
pub mod result {
    pub const SUCCESS: i32 = 0;
    pub const SYSTEM_ERROR: i32 = 2;
    pub const INTERNAL_ERROR: i32 = 3;
    pub const INVALID_ARGUMENT: i32 = 4;
    pub const INVALID_USAGE: i32 = 5;
    pub const IN_PROGRESS: i32 = 7;
}

/// RCCL's result for NCCL's `r`.
pub fn from_nccl(r: ncclResult_t) -> ncclResult_t {
    if (result::SUCCESS..=result::IN_PROGRESS).contains(&r) { r } else { result::INTERNAL_ERROR }
}

/// Bytes of an element of `ncclDataType_t` `t` (int8, uint8, int32, uint32, int64, uint64, float16, float32,
/// float64, bfloat16, float8 e4m3, float8 e5m2), None for other values.
pub fn element_bytes(t: c_int) -> Option<usize> {
    match t {
        0 | 1 | 10 | 11 => Some(1),
        6 | 9 => Some(2),
        2 | 3 | 7 => Some(4),
        4 | 5 | 8 => Some(8),
        _ => None,
    }
}

/// librccl, the library whose return values its `zlocm_entry::Ret` gives.
struct Rccl;

impl zlocm_entry::Ret<Rccl> for ncclResult_t {
    fn unimplemented() -> Self {
        result::INVALID_USAGE
    }
    fn panicked() -> Self {
        result::INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != result::SUCCESS).then_some(i64::from(*self))
    }
}

/// Runs an entry point, panics turned into `ncclInternalError` instead of unwinding into C.
fn call(name: &str, f: impl FnOnce() -> ncclResult_t) -> ncclResult_t {
    zlocm_entry::call::<Rccl, _>(name, f)
}

/// NCCL, loaded once; `Err` says why it could not be.
fn nccl() -> Result<&'static libloading::Library, &'static str> {
    static NCCL: OnceLock<Result<libloading::Library, String>> = OnceLock::new();
    NCCL.get_or_init(open).as_ref().map_err(String::as_str)
}

fn open() -> Result<libloading::Library, String> {
    let named = std::env::var("ZLOCM_NCCL").ok().filter(|p| !p.is_empty());
    // The directory this library was loaded from: torch's `torch/lib`, for its `librccl.so`.
    let beside = zlocm_entry::own_path().and_then(|p| Some(p.rsplit_once('/')?.0.to_string()));
    let wheel = beside.map(|dir| format!("{dir}/../../nvidia/nccl/lib/libnccl.so.2"));
    zlocm_entry::open_first(named.into_iter().chain(wheel).chain(["libnccl.so.2".to_string()])).map_err(|e| {
        format!("NCCL not found ({e}): install it (pip install nvidia-nccl-cu13) or name libnccl.so.2 in ZLOCM_NCCL")
    })
}

/// NCCL's function `name` (NUL-terminated), resolved once into `slot`; None when NCCL or the function is missing,
/// which is reported once.
fn symbol(slot: &OnceLock<Option<usize>>, name: &CStr) -> Option<usize> {
    *slot.get_or_init(|| {
        let lib = match nccl() {
            Ok(lib) => lib,
            Err(e) => {
                zlocm_entry::warn_once(&format!("librccl: {e}"));
                return None;
            }
        };
        // SAFETY: the address is only called through the type of the function's declaration in nccl.h.
        match unsafe { lib.get::<unsafe extern "C" fn()>(name.to_bytes_with_nul()) } {
            Ok(f) => Some(*f as usize),
            Err(_) => {
                zlocm_entry::warn_once(&format!(
                    "librccl: this NCCL has no {}: a newer one does",
                    name.to_string_lossy()
                ));
                None
            }
        }
    })
}

/// Entry points that are NCCL's function of the same name, with the same arguments.
macro_rules! forward {
    ($( $name:ident ( $($arg:ident : $ty:ty),* $(,)? ); )*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> ncclResult_t {
            static F: OnceLock<Option<usize>> = OnceLock::new();
            call(stringify!($name), || {
                let Some(f) = symbol(&F, &CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).unwrap())
                else {
                    return result::INVALID_USAGE;
                };
                // SAFETY: `f` is NCCL's function of this name, whose parameters these are (nccl.h); the arguments
                // are the caller's, as RCCL's API takes them.
                let f: unsafe extern "C" fn($($ty),*) -> ncclResult_t = unsafe { std::mem::transmute(f) };
                from_nccl(unsafe { f($($arg),*) })
            })
        }
    )*};
}

forward! {
    ncclGetVersion(version: *mut c_int);
    ncclGetUniqueId(id: *mut c_void);
    ncclCommInitRank(comm: *mut ncclComm_t, nranks: c_int, id: UniqueId, rank: c_int);
    ncclCommInitRankConfig(comm: *mut ncclComm_t, nranks: c_int, id: UniqueId, rank: c_int, config: *mut c_void);
    ncclCommInitRankScalable(comm: *mut ncclComm_t, nranks: c_int, rank: c_int, nid: c_int, ids: *mut c_void,
        config: *mut c_void);
    ncclCommInitAll(comms: *mut ncclComm_t, ndev: c_int, devices: *const c_int);
    ncclCommFinalize(comm: ncclComm_t);
    ncclCommDestroy(comm: ncclComm_t);
    ncclCommAbort(comm: ncclComm_t);
    ncclCommSplit(comm: ncclComm_t, color: c_int, key: c_int, newcomm: *mut ncclComm_t, config: *mut c_void);
    ncclCommShrink(comm: ncclComm_t, exclude: *mut c_int, count: c_int, newcomm: *mut ncclComm_t,
        config: *mut c_void, flags: c_int);
    ncclCommCount(comm: ncclComm_t, count: *mut c_int);
    ncclCommCuDevice(comm: ncclComm_t, device: *mut c_int);
    ncclCommUserRank(comm: ncclComm_t, rank: *mut c_int);
    ncclCommRegister(comm: ncclComm_t, buff: *mut c_void, size: usize, handle: *mut *mut c_void);
    ncclCommDeregister(comm: ncclComm_t, handle: *mut c_void);
    ncclCommWindowRegister(comm: ncclComm_t, buff: *mut c_void, size: usize, win: *mut *mut c_void, flags: c_int);
    ncclCommWindowDeregister(comm: ncclComm_t, win: *mut c_void);
    ncclMemAlloc(ptr: *mut *mut c_void, size: usize);
    ncclMemFree(ptr: *mut c_void);
    ncclRedOpCreatePreMulSum(op: *mut c_int, scalar: *mut c_void, datatype: c_int, residence: c_int,
        comm: ncclComm_t);
    ncclRedOpDestroy(op: c_int, comm: ncclComm_t);
    ncclReduce(sendbuff: *const c_void, recvbuff: *mut c_void, count: usize, datatype: c_int, op: c_int, root: c_int,
        comm: ncclComm_t, stream: Stream);
    ncclBcast(buff: *mut c_void, count: usize, datatype: c_int, root: c_int, comm: ncclComm_t, stream: Stream);
    ncclBroadcast(sendbuff: *const c_void, recvbuff: *mut c_void, count: usize, datatype: c_int, root: c_int,
        comm: ncclComm_t, stream: Stream);
    ncclAllReduce(sendbuff: *const c_void, recvbuff: *mut c_void, count: usize, datatype: c_int, op: c_int,
        comm: ncclComm_t, stream: Stream);
    ncclReduceScatter(sendbuff: *const c_void, recvbuff: *mut c_void, recvcount: usize, datatype: c_int, op: c_int,
        comm: ncclComm_t, stream: Stream);
    ncclAllGather(sendbuff: *const c_void, recvbuff: *mut c_void, sendcount: usize, datatype: c_int,
        comm: ncclComm_t, stream: Stream);
    ncclSend(sendbuff: *const c_void, count: usize, datatype: c_int, peer: c_int, comm: ncclComm_t, stream: Stream);
    ncclRecv(recvbuff: *mut c_void, count: usize, datatype: c_int, peer: c_int, comm: ncclComm_t, stream: Stream);
}

/// `ncclCommGetAsyncError`, its result as RCCL's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommGetAsyncError(comm: ncclComm_t, error: *mut ncclResult_t) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommGetAsyncError", || {
        let Some(f) = symbol(&F, c"ncclCommGetAsyncError") else { return result::INVALID_USAGE };
        // SAFETY: NCCL's function of this name; the arguments are the caller's.
        let f: unsafe extern "C" fn(ncclComm_t, *mut ncclResult_t) -> ncclResult_t = unsafe { std::mem::transmute(f) };
        let r = from_nccl(unsafe { f(comm, error) });
        // SAFETY: NCCL wrote it, if it is not null.
        if let Some(e) = unsafe { error.as_mut() } {
            *e = from_nccl(*e);
        }
        r
    })
}

/// NCCL's text for `r`, or a fixed one without NCCL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGetErrorString(r: ncclResult_t) -> *const c_char {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    match symbol(&F, c"ncclGetErrorString") {
        // SAFETY: NCCL's function of this name, which takes any value.
        Some(f) => unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(ncclResult_t) -> *const c_char>(f)(r) },
        None => c"(zlocm: NCCL not loaded)".as_ptr(),
    }
}

/// NCCL's last error message for `comm`, or a fixed one without NCCL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGetLastError(comm: ncclComm_t) -> *const c_char {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    match symbol(&F, c"ncclGetLastError") {
        // SAFETY: NCCL's function of this name; the communicator is the caller's (null for the last of any).
        Some(f) => unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(ncclComm_t) -> *const c_char>(f)(comm) },
        None => c"(zlocm: NCCL not loaded)".as_ptr(),
    }
}

/// The number of ranks of `comm`, and this one's.
unsafe fn ranks(comm: ncclComm_t) -> Result<(c_int, c_int), ncclResult_t> {
    let (mut n, mut me) = (0, 0);
    // SAFETY: the caller's communicator; the counts are written.
    let r = unsafe { ncclCommCount(comm, &mut n) };
    if r != result::SUCCESS {
        return Err(r);
    }
    // SAFETY: as above.
    let r = unsafe { ncclCommUserRank(comm, &mut me) };
    if r != result::SUCCESS {
        return Err(r);
    }
    Ok((n, me))
}

/// `post` between `ncclGroupStart` and `ncclGroupEnd`: its first failure, else the group's result. The group is
/// ended even after a failure, as NCCL requires.
unsafe fn grouped(post: impl FnOnce() -> ncclResult_t) -> ncclResult_t {
    let r = ncclGroupStart();
    if r != result::SUCCESS {
        return r;
    }
    let posted = post();
    let ended = ncclGroupEnd();
    if posted != result::SUCCESS { posted } else { ended }
}

/// `count` elements of `datatype` from `base`, `at` elements in, as an address.
fn at(base: *const c_void, at: usize, datatype: c_int) -> *mut c_void {
    base.cast::<u8>().wrapping_add(at * element_bytes(datatype).unwrap_or(0)).cast_mut().cast()
}

/// A send of `count` elements from a buffer to `peer`, or a receive of them from it into a buffer.
enum Transfer {
    Send(*const c_void, usize, c_int),
    Recv(*mut c_void, usize, c_int),
}

/// The transfers `plan` lists for the communicator's number of ranks and this rank, posted in one group: their
/// first failure, else the group's result.
///
/// # Safety
/// `comm` and `stream` are the caller's, and each transfer's buffer holds its elements, as the API requires.
unsafe fn exchange(
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
    plan: impl FnOnce(c_int, c_int) -> Vec<Transfer>,
) -> ncclResult_t {
    if element_bytes(datatype).is_none() {
        return result::INVALID_ARGUMENT;
    }
    // SAFETY: the caller's communicator.
    let transfers = match unsafe { ranks(comm) } {
        Ok((n, me)) => plan(n, me),
        Err(r) => return r,
    };
    // SAFETY: as the caller promises.
    unsafe {
        grouped(|| {
            for t in transfers {
                let r = match t {
                    Transfer::Send(buf, count, peer) => ncclSend(buf, count, datatype, peer, comm, stream),
                    Transfer::Recv(buf, count, peer) => ncclRecv(buf, count, datatype, peer, comm, stream),
                };
                if r != result::SUCCESS {
                    return r;
                }
            }
            result::SUCCESS
        })
    }
}

/// Each rank's `count` elements from `sendbuff` (rank r's at r × count) to that rank, and each rank's into `recvbuff`
/// (at r × count): sends and receives in a group.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllToAll(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclAllToAll", || {
        // SAFETY: the buffers hold n × count elements each, as the API requires; the rest is the caller's.
        unsafe {
            exchange(datatype, comm, stream, |n, _| {
                (0..n)
                    .flat_map(|p| {
                        let k = p as usize * count;
                        [
                            Transfer::Send(at(sendbuff, k, datatype), count, p),
                            Transfer::Recv(at(recvbuff, k, datatype), count, p),
                        ]
                    })
                    .collect()
            })
        }
    })
}

/// `ncclAllToAll` with each rank's count and place (in elements) given: `sendcounts[r]` elements from
/// `sendbuff + sdispls[r]` to rank r, `recvcounts[r]` from it to `recvbuff + rdispls[r]`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllToAllv(
    sendbuff: *const c_void,
    sendcounts: *const usize,
    sdispls: *const usize,
    recvbuff: *mut c_void,
    recvcounts: *const usize,
    rdispls: *const usize,
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclAllToAllv", || {
        if [sendcounts, sdispls, recvcounts, rdispls].iter().any(|p| p.is_null()) {
            return result::INVALID_ARGUMENT;
        }
        // SAFETY: each array holds a value per rank and the buffers what they say, as the API requires.
        unsafe {
            exchange(datatype, comm, stream, |n, _| {
                let n = n as usize;
                let (sc, sd) = (std::slice::from_raw_parts(sendcounts, n), std::slice::from_raw_parts(sdispls, n));
                let (rc, rd) = (std::slice::from_raw_parts(recvcounts, n), std::slice::from_raw_parts(rdispls, n));
                (0..n)
                    .flat_map(|p| {
                        [
                            Transfer::Send(at(sendbuff, sd[p], datatype), sc[p], p as c_int),
                            Transfer::Recv(at(recvbuff, rd[p], datatype), rc[p], p as c_int),
                        ]
                    })
                    .collect()
            })
        }
    })
}

/// Each rank's `sendcount` elements to `root`, which receives rank r's at r × sendcount in `recvbuff`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGather(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    sendcount: usize,
    datatype: c_int,
    root: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclGather", || {
        // SAFETY: the buffers hold what the API requires of them.
        unsafe {
            exchange(datatype, comm, stream, |n, me| {
                // The root receives from every rank, itself included.
                let senders = if me == root { 0..n } else { 0..0 };
                senders
                    .map(|p| Transfer::Recv(at(recvbuff, p as usize * sendcount, datatype), sendcount, p))
                    .chain([Transfer::Send(sendbuff, sendcount, root)])
                    .collect()
            })
        }
    })
}

/// `root`'s `recvcount` elements at r × recvcount in `sendbuff` to each rank r's `recvbuff`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclScatter(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    recvcount: usize,
    datatype: c_int,
    root: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclScatter", || {
        // SAFETY: the buffers hold what the API requires of them.
        unsafe {
            exchange(datatype, comm, stream, |n, me| {
                // The root sends to every rank, itself included.
                let receivers = if me == root { 0..n } else { 0..0 };
                receivers
                    .map(|p| Transfer::Send(at(sendbuff, p as usize * recvcount, datatype), recvcount, p))
                    .chain([Transfer::Recv(recvbuff, recvcount, root)])
                    .collect()
            })
        }
    })
}

/// RCCL's name of algorithm `algo` (NCCL's seven, then RCCL's direct, MSCCL and MSCCL++) into `name`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rcclGetAlgoName(algo: c_int, name: *mut *const c_char) -> ncclResult_t {
    const NAMES: [&CStr; 10] = [
        c"Tree",
        c"Ring",
        c"CollNetDirect",
        c"CollNetChain",
        c"NVLS",
        c"NVLSTree",
        c"PAT",
        c"Direct",
        c"MSCCL",
        c"MSCCLPP",
    ];
    name_of(&NAMES, algo, name)
}

/// RCCL's name of protocol `protocol` (LL, LL128, Simple) into `name`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rcclGetProtocolName(protocol: c_int, name: *mut *const c_char) -> ncclResult_t {
    name_of(&[c"LL", c"LL128", c"Simple"], protocol, name)
}

fn name_of(names: &[&'static CStr], k: c_int, out: *mut *const c_char) -> ncclResult_t {
    let Some(n) = usize::try_from(k).ok().and_then(|k| names.get(k)) else { return result::INVALID_ARGUMENT };
    // SAFETY: the caller's place for the name, if not null.
    match unsafe { out.as_mut() } {
        Some(out) => {
            *out = n.as_ptr();
            result::SUCCESS
        }
        None => result::INVALID_ARGUMENT,
    }
}

/// NCCL's `ncclGroupStart` or `ncclGroupEnd` (`name`), resolved into `slot`.
fn group_call(slot: &OnceLock<Option<usize>>, name: &CStr) -> ncclResult_t {
    let Some(f) = symbol(slot, name) else { return result::INVALID_USAGE };
    // SAFETY: NCCL's function of this name, which takes no arguments.
    from_nccl(unsafe { std::mem::transmute::<usize, unsafe extern "C" fn() -> ncclResult_t>(f)() })
}

/// Starts a group (NCCL's), whose all-reduces with bias add it when the outermost group ends.
#[unsafe(no_mangle)]
pub extern "C" fn ncclGroupStart() -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclGroupStart", || {
        let r = group_call(&F, c"ncclGroupStart");
        if r == result::SUCCESS {
            bias::group_started();
        }
        r
    })
}

/// Ends a group (NCCL's), then adds the biases of its all-reduces with bias if it is the outermost.
#[unsafe(no_mangle)]
pub extern "C" fn ncclGroupEnd() -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclGroupEnd", || bias::group_ended(group_call(&F, c"ncclGroupEnd")))
}

/// Ends a group without running it (NCCL's simulation), and with it the waiting biases of the outermost.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGroupSimulateEnd(info: *mut c_void) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclGroupSimulateEnd", || {
        let Some(f) = symbol(&F, c"ncclGroupSimulateEnd") else { return result::INVALID_USAGE };
        // SAFETY: NCCL's function of this name; `info` is the caller's simulation record.
        let f = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> ncclResult_t>(f) };
        bias::group_simulated(from_nccl(unsafe { f(info) }))
    })
}

/// RCCL's tuning query, which its release build refuses (it is built without `RCCL_EXPOSE_STATIC`, so the function
/// returns `ncclInvalidUsage` before reading its arguments).
#[unsafe(no_mangle)]
pub extern "C" fn rcclGetAlgoInfo() -> ncclResult_t {
    call("rcclGetAlgoInfo", || {
        zlocm_entry::warn_once("librccl: rcclGetAlgoInfo needs RCCL built with RCCL_EXPOSE_STATIC, which it is not");
        result::INVALID_USAGE
    })
}

/// NCCL's all-reduce of `count` elements, then `recvbuff[i] = op(acc[i], recvbuff[i])` on the stream (`bias`). As
/// RCCL's: a null `acc` is an invalid argument, and only gfx942 and gfx950 have the kernels (`ncclInvalidUsage` on
/// gfx1250).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllReduceWithBias(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    op: c_int,
    comm: ncclComm_t,
    stream: Stream,
    acc: *const c_void,
) -> ncclResult_t {
    call("ncclAllReduceWithBias", || {
        if acc.is_null() {
            return result::INVALID_ARGUMENT;
        }
        if std::env::var("ZLOCM_ARCH").is_ok_and(|a| a.starts_with("gfx1250")) {
            zlocm_entry::warn_once("librccl: RCCL has no all-reduce with bias on gfx1250 (only gfx942 and gfx950)");
            return result::INVALID_USAGE;
        }
        let (ctx, kernel) = match bias::context_of(stream).and_then(|c| Ok((c, bias::resolve(c, datatype, op)?))) {
            Ok(v) => v,
            Err(r) => return r,
        };
        // SAFETY: the caller's arguments, as NCCL's all-reduce takes them.
        let r = unsafe { ncclAllReduce(sendbuff, recvbuff, count, datatype, op, comm, stream) };
        let b = bias::Bias { recv: recvbuff, acc, count, datatype, op, comm, stream, ctx, kernel };
        // SAFETY: the buffers hold `count` elements, as the API requires.
        unsafe { bias::after(b, r) }
    })
}

/// MSCCL's algorithm loading, which RCCL 2.27 keeps only as a deprecated entry point that does nothing and
/// succeeds (`src/msccl.cc`).
#[unsafe(no_mangle)]
pub extern "C" fn mscclLoadAlgo(_path: *const c_char, _handle: *mut c_int, _rank: c_int) -> ncclResult_t {
    call("mscclLoadAlgo", || msccl_deprecated("mscclLoadAlgo"))
}

/// MSCCL's algorithm run: deprecated in RCCL 2.27, which does nothing and succeeds.
#[unsafe(no_mangle)]
pub extern "C" fn mscclRunAlgo(
    _sendbuff: *const c_void,
    _sendcounts: *const usize,
    _sdispls: *const usize,
    _recvbuff: *mut c_void,
    _recvcounts: *const usize,
    _rdispls: *const usize,
    _count: usize,
    _datatype: c_int,
    _root: c_int,
    _peer: c_int,
    _op: c_int,
    _handle: c_int,
    _comm: ncclComm_t,
    _stream: Stream,
) -> ncclResult_t {
    call("mscclRunAlgo", || msccl_deprecated("mscclRunAlgo"))
}

/// MSCCL's algorithm unloading: deprecated in RCCL 2.27, which does nothing and succeeds.
#[unsafe(no_mangle)]
pub extern "C" fn mscclUnloadAlgo(_handle: c_int) -> ncclResult_t {
    call("mscclUnloadAlgo", || msccl_deprecated("mscclUnloadAlgo"))
}

/// RCCL's warning for a deprecated MSCCL entry point, once, and its success.
fn msccl_deprecated(name: &str) -> ncclResult_t {
    zlocm_entry::warn_once(&format!("librccl: {name} is deprecated. Function call has no effect."));
    result::SUCCESS
}

/// Makes RCCL read its debug settings again: NCCL reads its own once, so nothing.
#[unsafe(no_mangle)]
pub extern "C" fn ncclResetDebugInit() {}

/// The rocprofiler-register import marker: the version code RCCL 2.27's returns.
#[unsafe(no_mangle)]
pub extern "C" fn rocprofiler_register_import_rccl() -> u32 {
    0x58b3
}

/// `latency_profiler::CollTrace`'s destructors, which RCCL exports; zlocm makes no such object.
#[unsafe(export_name = "_ZN16latency_profiler9CollTraceD1Ev")]
pub extern "C" fn coll_trace_destroy(_this: *mut c_void) {}

#[unsafe(export_name = "_ZN16latency_profiler9CollTraceD2Ev")]
pub extern "C" fn coll_trace_destroy_base(_this: *mut c_void) {}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rccl/lib.rs"]
mod tests;
