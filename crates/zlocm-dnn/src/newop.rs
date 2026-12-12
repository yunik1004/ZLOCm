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
