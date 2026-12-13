//! What the modules of MIOpen's newer operations (`norm`, `misc`, `loss`, `adam`) share: optional tensors as kernel
//! arguments, the refusal of a problem no MIOpen solver takes, and running one call's work on a handle.

use crate::entry::{BAD_PARM, R, Status, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch};
use crate::object;
use crate::tensor::TensorDesc;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorDescriptor_t;
use zlocm_kernels::{Kernels, Shape};

/// The status of a problem MIOpen has no solver for (`miopenStatusNotImplemented`, "No solver found").
pub const NO_SOLVER: Status = miopenStatusNotImplemented;

/// Fails with `NO_SOLVER` unless `c`; logs `what` with `ZLOCM_LOG=trace`.
pub fn applicable(c: bool, what: &str) -> R {
    if c {
        return Ok(());
    }
    if zlocm_entry::tracing() {
        eprintln!("zlocm: MIOpen: no solver: {what}");
    }
    Err(NO_SOLVER)
}

/// The tensor descriptor `d`, or `None` when it is null.
pub fn opt(d: miopenTensorDescriptor_t) -> R<Option<&'static TensorDesc>> {
    object::get_opt::<TensorDesc, _>(d)
}

/// The tensor descriptor `d`, which must not be null.
pub fn req(d: miopenTensorDescriptor_t) -> R<&'static TensorDesc> {
    object::get::<TensorDesc, _>(d)
}

/// A tensor as a kernel argument: its layout, and its memory (0 for none).
#[derive(Clone, Copy, Default)]
pub struct Arg {
    pub t: TensorInfo,
    pub p: u64,
}

/// The tensor of descriptor `d` at `p`: none when `p` is null; `miopenStatusBadParm` for memory without a
/// descriptor.
pub fn arg(d: miopenTensorDescriptor_t, p: *const c_void) -> R<(Arg, Option<&'static TensorDesc>)> {
    if p.is_null() {
        return Ok((Arg::default(), opt(d)?));
    }
    let t = req(d)?;
    Ok((Arg { t: TensorInfo::of(t)?, p: p as u64 }, Some(t)))
}

/// `t` at `p`.
pub fn of(t: &TensorDesc, p: *const c_void) -> R<Arg> {
    Ok(Arg { t: TensorInfo::of(t)?, p: p as u64 })
}

/// Runs one call's work on handle `h` (timed when profiling is on).
pub fn run(h: zlocm_dnn_sys::miopenHandle_t, f: impl FnOnce(&mut Handle) -> R) -> Status {
    status(handle(h).and_then(|h| h.timed(f)))
}

/// Writes `v` to the output `p`; `miopenStatusBadParm` when it is null.
pub fn put<T>(p: Option<&mut T>, v: T) -> R {
    *p.ok_or(BAD_PARM)? = v;
    Ok(())
}

/// Launches `name` with `blocks` blocks of `threads`.
///
/// # Safety
/// As `kernels::launch`.
pub unsafe fn blocks(k: &Kernels, h: &Handle, name: &str, blocks: u64, threads: u32, args: &[*const c_void]) -> R {
    if blocks == 0 {
        return Ok(());
    }
    let blocks = u32::try_from(blocks).map_err(|_| NO_SOLVER)?;
    let shape = Shape { grid: (blocks, 1, 1), block: (threads, 1, 1), shared: 0 };
    // SAFETY: the caller's.
    unsafe { launch(k, h, name, shape, args) }
}

/// Elements of `lens`.
pub fn numel(lens: &[usize]) -> usize {
    lens.iter().product()
}

/// The bytes of MIOpen's `MultiBufferWorkspaceTraits` over parts of `sizes` bytes, each padded to 256 bytes
/// (buffer_info.cpp:151-170).
pub fn multi_buffer(sizes: &[usize]) -> usize {
    sizes.iter().map(|s| s.next_multiple_of(256)).sum()
}

/// The compute units MIOpen's `Handle::GetMaxComputeUnits` reports (hip/handlehip.cpp:729-742): `MIOPEN_DEVICE_CU`
/// when above 0, else the device's multiprocessor count, as the process's HIP reports it when one is loaded (zlocm's
/// HIP answers from `ZLOCM_ARCH`'s profile when that is set), else as the CUDA driver does.
pub fn compute_units(h: &mut Handle) -> R<usize> {
    let env = std::env::var("MIOPEN_DEVICE_CU").ok().and_then(|v| {
        let v = v.trim();
        match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
            Some(hex) => usize::from_str_radix(hex, 16).ok(),
            None => v.parse().ok(),
        }
    });
    if let Some(n) = env.filter(|&n| n > 0) {
        return Ok(n);
    }
    if let Some(n) = hip_compute_units() {
        return Ok(n);
    }
    let device = h.device()?;
    let d = crate::handle::drv()?;
    let mut n = 0;
    // SAFETY: writes one int.
    crate::handle::cu(unsafe { (d.cuDeviceGetAttribute)(&mut n, zlocm_cuda::attr::MULTIPROCESSOR_COUNT, device) })?;
    Ok(n.max(0) as usize)
}

/// `hipDeviceAttributeMultiprocessorCount` of the current device from the HIP the process has loaded, if any.
fn hip_compute_units() -> Option<usize> {
    use std::ffi::c_int;
    // glibc's RTLD_LAZY | RTLD_NOLOAD: only a HIP already loaded, in whatever scope.
    const FLAGS: c_int = 0x1 | 0x4;
    // SAFETY: only finds a library already loaded; its initializers have run.
    let hip = unsafe { libloading::os::unix::Library::open(Some("libamdhip64.so.7"), FLAGS) }.ok()?;
    // SAFETY: HIP's functions of these names and types (hip_runtime_api.h).
    unsafe {
        let get_device = hip.get::<unsafe extern "C" fn(*mut c_int) -> c_int>(b"hipGetDevice\0").ok()?;
        let attribute =
            hip.get::<unsafe extern "C" fn(*mut c_int, c_int, c_int) -> c_int>(b"hipDeviceGetAttribute\0").ok()?;
        let (mut device, mut cus) = (0, 0);
        const MULTIPROCESSOR_COUNT: c_int = 63;
        (get_device(&mut device) == 0 && attribute(&mut cus, MULTIPROCESSOR_COUNT, device) == 0 && cus > 0)
            .then_some(cus as usize)
    }
}

/// The split of MIOpen's two-pass layer-normalization backward and sum/product reductions
/// (include/miopen/layernorm/utils.hpp:57-83, reduce/utils.hpp:37-64), whose workspace holds `split` partial
/// results of each of `n` outputs, each reducing `len` values: with `need` = 256 * 4 * compute units work items, a
/// split when `n` <= `need` < `n * len`, doubling from 1 while `split * n` < `need` and `split` < sqrt(`len`).
pub fn parallelism(cus: usize, n: usize, len: usize) -> Option<usize> {
    let need = 256 * cus * 4;
    if n > need || n.saturating_mul(len) <= need {
        return None;
    }
    let mut split = 1usize;
    while split * n < need && (split as f64) < (len as f64).sqrt() {
        split *= 2;
    }
    Some(split)
}
