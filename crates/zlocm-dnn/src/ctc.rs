//! MIOpen's CTC loss (`ctc.cpp`, `ocl/ctcocl.cpp`, `kernels/MIOpenCTCLoss.cl` of MIOpen 7.2.4): its checks and
//! workspace size on the host labels and lengths, the workspace laid out as MIOpen lays it out (input lengths, label
//! lengths, label offsets, repeat counts, labels and the extended label sequences as ints, then the log-softmax of
//! the activations, the forward variables and the backward rows, in elements of the data type), the log-softmax by
//! the library's softmax, and MIOpen's `CTCLossGPU` (`ops_ctc.cu`). The host arrays go to the workspace in one copy,
//! which MIOpen's `hipMemcpyWithStream` copies also wait for. MIOpen reads labels and lengths from host memory;
//! programs also pass device memory, which is read back first. Negative label ids are refused, empty label
//! sequences and sequences without input steps get their loss, and the gradient past each input length is 0, where
//! MIOpen's kernel goes wrong (`ops_ctc.cu`, `docs/ARCHITECTURE.md`).

use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::{Handle, drv, handle};
use crate::kernels::launch;
use crate::object::{self, Kind};
use crate::ops::{CTC, addr};
use crate::softmax::softmax_forward;
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenSoftmaxAlgorithm_t::MIOPEN_SOFTMAX_LOG;
use zlocm_dnn_sys::miopenSoftmaxMode_t::MIOPEN_SOFTMAX_MODE_CHANNEL;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

/// A MIOpen CTC loss descriptor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctc {
    pub dtype: u32,
    pub blank: c_int,
    pub apply_softmax: bool,
}

impl Kind for Ctc {
    const TAG: u64 = 0x7a6c_6f63_6d63_7463;
}

impl Default for Ctc {
    fn default() -> Self {
        Self { dtype: miopenFloat, blank: 0, apply_softmax: true }
    }
}

fn ctc<'a>(d: miopenCTCLossDescriptor_t) -> R<&'a Ctc> {
    object::get::<Ctc, _>(d)
}

/// Whether `p` is device memory (as opposed to host memory the program owns).
fn on_device(p: *const c_int) -> bool {
    const MEMORY_TYPE: c_int = 2;
    const DEVICE: u32 = 2;
    let Ok(d) = drv() else { return false };
    let mut t: u32 = 0;
    // SAFETY: queries the attribute into `t`; fails (host memory) without touching it.
    let r = unsafe { (d.cuPointerGetAttribute)((&mut t as *mut u32).cast(), MEMORY_TYPE, p as u64) };
    r == 0 && t == DEVICE
}

/// `n` ints at `p`, in host or device memory.
///
/// # Safety
/// `p` holds `n` ints.
unsafe fn ints(h: &Handle, p: *const c_int, n: usize) -> R<Vec<c_int>> {
    check(!p.is_null() || n == 0, "CTC: null array")?;
    if n == 0 {
        return Ok(vec![]);
    }
    if on_device(p) {
        let mut b = vec![0u8; n * 4];
        h.download(&mut b, p as u64)?;
        Ok(b.as_chunks::<4>().0.iter().map(|&c| c_int::from_ne_bytes(c)).collect())
    } else {
        // SAFETY: the caller's.
        Ok(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
}

/// Fails with `status` (MIOpen's `MIOPEN_THROW`) unless `c`.
fn throw(c: bool, s: Status, what: &str) -> R {
    if c {
        return Ok(());
    }
    if zlocm_entry::tracing() {
        eprintln!("zlocm: MIOpen: CTC: {what}");
    }
    Err(s)
}

/// MIOpen's problem: the shape, and the ints the workspace starts with.
struct Problem {
    t: usize,
    n: usize,
    a: usize,
    max_label: usize,
    total_label: usize,
    /// Input lengths, label lengths, label offsets, repeats (N each), then the labels.
    dims: Vec<c_int>,
}

impl Problem {
    /// `GetCTCLossWorkspaceSize`'s count: the ints, then T*N*A + T*N*S + 2*N*S floats (S = 2 * max label + 1),
    /// whatever the data type.
    fn workspace(&self) -> usize {
        let s = 2 * self.max_label + 1;
        let ints = 4 * self.n + self.total_label + self.n * s;
        let dat = self.t * self.n * self.a + self.t * self.n * s + 2 * self.n * s;
        dat * 4 + ints * 4
    }
}

/// The labels and lengths read and checked as MIOpen's host loop checks them, failing with `bad` (BadParm when
/// sizing the workspace, UnknownError in the loss).
///
/// # Safety
/// The arrays hold what the tensors' batch size says.
#[allow(clippy::too_many_arguments)]
unsafe fn problem(
    h: &Handle,
    probs: &TensorDesc,
    grads: &TensorDesc,
    labels: *const c_int,
    label_lengths: *const c_int,
    input_lengths: *const c_int,
    bad: Status,
) -> R<Problem> {
    check(probs.lens.len() >= 3 && grads.lens.len() >= 3, "CTC: probabilities are T, N, A")?;
    throw(probs.lens[..3] == grads.lens[..3], bad, "probs tensor's dimension does not match gradients tensor's")?;
    let (t, n, a) = (probs.lens[0], probs.lens[1], probs.lens[2]);
    // SAFETY: the caller's.
    let (ll, il) = unsafe { (ints(h, label_lengths, n)?, ints(h, input_lengths, n)?) };
    // MIOpen sums the lengths as they are; a negative one would make it read before the labels.
    check(ll.iter().all(|&l| l >= 0), "CTC: negative label length")?;
    let total: usize = ll.iter().map(|&l| l as usize).sum();
    // SAFETY: the caller's: the labels of all sequences, one after another.
    let lab = unsafe { ints(h, labels, total)? };
    let (mut offsets, mut repeats) = (vec![0; n], vec![0; n]);
    let mut at = 0usize;
    for i in 0..n {
        throw(il[i] as i64 <= t as i64, bad, "Wrong input time step")?;
        offsets[i] = at as c_int;
        let seq = &lab[at..at + ll[i] as usize];
        // MIOpen refuses ids past the classes only; a negative one indexes before each step's row.
        throw(seq.iter().all(|&x| x >= 0 && (x as i64) < a as i64), bad, "Wrong label id")?;
        repeats[i] = seq.windows(2).filter(|w| w[0] == w[1]).count() as c_int;
        throw(ll[i] + repeats[i] <= il[i], bad, "Error: label length exceeds input time step")?;
        at += ll[i] as usize;
    }
    let max_label = ll.iter().copied().max().unwrap_or(0) as usize;
    let dims = [il, ll, offsets, repeats, lab].concat();
    Ok(Problem { t, n, a, max_label, total_label: total, dims })
}

/// `GetMaxMemoryAllocSize`: 85% of the device's memory.
fn max_alloc() -> R<usize> {
    let d = drv()?;
    let (mut free, mut total) = (0usize, 0usize);
    // SAFETY: two out-parameters.
    crate::handle::cu(unsafe { (d.cuMemGetInfo_v2)(&mut free, &mut total) })?;
    Ok((total as f64 * 0.85).floor() as usize)
}

/// The kernel's arguments (`CtcArgs` of `ops_ctc.cu`).
#[repr(C)]
struct Args {
    probs: u64,
    ws: u64,
    dim: u64,
    losses: u64,
    grads: u64,
    batch: u32,
    classes: u32,
    max_t: u32,
    max_s: u32,
    lb_prime_offset: u64,
    alpha_offset: u64,
    beta_offset: u64,
    ps0: u64,
    ps1: u64,
    gs0: u64,
    gs1: u64,
    blank: i32,
    softmax: i32,
}

/// MIOpen's `CTCLossDescriptor::CTCLoss` on the checked problem `p`.
#[allow(clippy::too_many_arguments)]
fn ctc_loss(
    h: &mut Handle,
    c: &Ctc,
    probs: &TensorDesc,
    pp: u64,
    p: &Problem,
    losses: u64,
    grads: &TensorDesc,
    gp: u64,
    ws: u64,
    ws_size: usize,
) -> R {
    // MIOpen writes its workspace without looking at the size given; a short one is refused here.
    check(ws != 0 && ws_size >= p.workspace(), "CTC: workspace smaller than miopenGetCTCLossWorkspaceSize's")?;
    let half = probs.dtype == miopenHalf;
    let s = 2 * p.max_label + 1;
    let lb_prime_offset = 4 * p.n + p.total_label;
    let problog_offset = (lb_prime_offset + p.n * s) * if half { 2 } else { 1 };
    let alpha_offset = problog_offset + p.a * p.n * p.t;
    let beta_offset = alpha_offset + p.t * p.n * s;
    let bytes: Vec<u8> = p.dims.iter().flat_map(|v| v.to_ne_bytes()).collect();
    h.upload(ws, &bytes)?;
    let elem = if half { 2 } else { 4 };
    let (log_probs, ps0, ps1) = if c.apply_softmax {
        // A packed (T*N, A, 1, 1) view of the probabilities, whatever their strides.
        let d = TensorDesc::packed(probs.dtype, &[p.t * p.n, p.a, 1, 1])?;
        let out = ws + (problog_offset * elem) as u64;
        softmax_forward(h, 1.0, &d, pp, 0.0, &d, out, MIOPEN_SOFTMAX_LOG, MIOPEN_SOFTMAX_MODE_CHANNEL, None)?;
        (out, p.n * p.a, p.a)
    } else if probs.is_packed() {
        (pp, p.n * p.a, p.a)
    } else {
        (pp, probs.strides[0], probs.strides[1])
    };
    let (gs0, gs1) = if grads.is_packed() { (p.n * p.a, p.a) } else { (grads.strides[0], grads.strides[1]) };
    let wpg: u32 = if p.n <= 64 {
        256
    } else if p.n <= 128 {
        128
    } else {
        64
    };
    let glb = if p.n < 16384 / wpg as usize { p.n * wpg as usize } else { 16384 };
    let grp = (glb / wpg as usize) as u32;
    let blank = c.blank.clamp(0, p.a as c_int - 1);
    let u = |v: usize| v as u64;
    let args = Args {
        probs: log_probs,
        ws,
        dim: ws,
        losses,
        grads: gp,
        batch: p.n as u32,
        classes: p.a as u32,
        max_t: p.t as u32,
        max_s: s as u32,
        lb_prime_offset: u(lb_prime_offset),
        alpha_offset: u(alpha_offset),
        beta_offset: u(beta_offset),
        ps0: u(ps0),
        ps1: u(ps1),
        gs0: u(gs0),
        gs1: u(gs1),
        blank,
        softmax: i32::from(c.apply_softmax),
    };
    if grp == 0 {
        return Ok(());
    }
    let name = if half { "ctc_loss_f16" } else { "ctc_loss_f32" };
    let shape = Shape { grid: (grp, 1, 1), block: (wpg, 1, 1), shared: 0 };
    // SAFETY: the tensors' device memory and a workspace of MIOpen's size, laid out as above.
    unsafe { launch(&CTC, h, name, shape, &zlocm_kernels::args![args]) }
}

pub fn miopenCreateCTCLossDescriptor(d: Option<&mut miopenCTCLossDescriptor_t>) -> Status {
    status(object::create(d, Ctc::default()))
}

pub unsafe fn miopenDestroyCTCLossDescriptor(d: miopenCTCLossDescriptor_t) -> Status {
    status(object::destroy::<Ctc, _>(d))
}

pub unsafe fn miopenSetCTCLossDescriptor(
    d: miopenCTCLossDescriptor_t,
    dtype: miopenDataType_t::Type,
    blank: c_int,
    apply_softmax: bool,
) -> Status {
    status((|| {
        *object::get_mut::<Ctc, _>(d)? = Ctc { dtype, blank, apply_softmax };
        Ok(())
    })())
}

pub unsafe fn miopenGetCTCLossDescriptor(
    d: miopenCTCLossDescriptor_t,
    dtype: Option<&mut miopenDataType_t::Type>,
    blank: Option<&mut c_int>,
    apply_softmax: Option<&mut bool>,
) -> Status {
    status((|| {
        let c = ctc(d)?;
        *deref(dtype)? = c.dtype;
        *deref(blank)? = c.blank;
        *deref(apply_softmax)? = c.apply_softmax;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetCTCLossWorkspaceSize(
    h: miopenHandle_t,
    probs_desc: miopenTensorDescriptor_t,
    grads_desc: miopenTensorDescriptor_t,
    labels_p: *const c_int,
    label_lengths: *const c_int,
    input_lengths: *const c_int,
    _algo: miopenCTCLossAlgo_t::Type,
    d: miopenCTCLossDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let (h, _, pd, gd) = (handle(h)?, ctc(d)?, tensor(probs_desc)?, tensor(grads_desc)?);
        // SAFETY: the arrays hold the batch's labels and lengths (the API's contract).
        let p = unsafe { problem(h, pd, gd, labels_p, label_lengths, input_lengths, BAD_PARM)? };
        let total = p.workspace();
        throw(total <= max_alloc()?, BAD_PARM, "Error: Workspace size exceeds GPU memory capacity")?;
        *deref(size)? = total;
        Ok(())
    })())
}

/// bfloat16 is `miopenStatusNotImplemented`, other types than float and half `miopenStatusBadParm`.
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenCTCLoss(
    h: miopenHandle_t,
    probs_desc: miopenTensorDescriptor_t,
    probs: *const c_void,
    labels_p: *const c_int,
    label_lengths: *const c_int,
    input_lengths: *const c_int,
    losses: *mut c_void,
    grads_desc: miopenTensorDescriptor_t,
    grads: *mut c_void,
    _algo: miopenCTCLossAlgo_t::Type,
    d: miopenCTCLossDescriptor_t,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    status((|| {
        let (pd, gd) = (tensor(probs_desc)?, tensor(grads_desc)?);
        if pd.dtype == miopenBFloat16 || gd.dtype == miopenBFloat16 {
            return Err(miopenStatusNotImplemented);
        }
        let (h, c) = (handle(h)?, ctc(d)?);
        check(pd.dtype == miopenFloat || pd.dtype == miopenHalf, "CTC: float or half")?;
        // SAFETY: as `miopenGetCTCLossWorkspaceSize`.
        let p = unsafe { problem(h, pd, gd, labels_p, label_lengths, input_lengths, miopenStatusUnknownError)? };
        h.timed(|h| ctc_loss(h, c, pd, addr(probs), &p, addr(losses), gd, addr(grads), addr(ws), ws_size))
    })())
}
