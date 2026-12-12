//! MIOpen's CTC loss on cuDNN's (`cudnnCTCLoss`, which applies the softmax to its input and gives the gradient with
//! respect to that input). Probabilities given as such (no softmax layer) go in as their logarithm, and their
//! gradient comes back with respect to them; a blank label other than 0 is swapped with class 0 on the way in and
//! out (`ops_ctc.cu`). MIOpen reads labels and lengths from host memory; programs also pass device memory (PyTorch
//! does), which is copied to the host first.

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, drv, handle};
use crate::kernels::{TensorInfo, launch, linear};
use crate::object::{self, Kind};
use crate::ops::{CTC, addr};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct Fns {
        fn cudnnCreateCTCLossDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetCTCLossDescriptorEx(d: Desc, comp: u32, norm: u32, nan: u32) -> CudnnStatus;
        fn cudnnDestroyCTCLossDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnGetCTCLossWorkspaceSize(h: cudnn::Handle, pd: Desc, gd: Desc, labels: *const c_int,
            label_lengths: *const c_int, input_lengths: *const c_int, algo: u32, d: Desc, size: *mut usize)
            -> CudnnStatus;
        fn cudnnCTCLoss(h: cudnn::Handle, pd: Desc, probs: *const c_void, labels: *const c_int,
            label_lengths: *const c_int, input_lengths: *const c_int, costs: *mut c_void, gd: Desc,
            grads: *mut c_void, algo: u32, d: Desc, ws: *mut c_void, ws_size: usize) -> CudnnStatus;
    }
}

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

struct CudnnCtc(&'static Fns, Desc);

impl Drop for CudnnCtc {
    fn drop(&mut self) {
        // SAFETY: a descriptor this value owns.
        unsafe { (self.0.cudnnDestroyCTCLossDescriptor)(self.1) };
    }
}

fn cudnn_ctc() -> R<CudnnCtc> {
    let f = Fns::get()?;
    let mut d = std::ptr::null_mut();
    call!(f.cudnnCreateCTCLossDescriptor(&mut d))?;
    let c = CudnnCtc(f, d);
    // CUDNN_LOSS_NORMALIZATION_SOFTMAX: cuDNN applies the softmax to its input.
    call!(f.cudnnSetCTCLossDescriptorEx(d, cudnn::dt::FLOAT, 1, 0))?;
    Ok(c)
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
    check(!p.is_null(), "CTC: null array")?;
    if on_device(p) {
        let mut b = vec![0u8; n * 4];
        h.download(&mut b, p as u64)?;
        Ok(b.as_chunks::<4>().0.iter().map(|&c| c_int::from_ne_bytes(c)).collect())
    } else {
        // SAFETY: the caller's.
        Ok(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
}

/// The labels and lengths on the host, checked as MIOpen checks them, labels renumbered for cuDNN's blank 0.
struct Labels {
    labels: Vec<c_int>,
    label_lengths: Vec<c_int>,
    input_lengths: Vec<c_int>,
}

/// # Safety
/// The arrays hold what the tensors' batch size says.
unsafe fn labels(
    h: &Handle,
    c: &Ctc,
    probs: &TensorDesc,
    labels: *const c_int,
    label_lengths: *const c_int,
    input_lengths: *const c_int,
) -> R<Labels> {
    check(probs.lens.len() == 3, "CTC: probabilities are T, N, A")?;
    let (t, n, a) = (probs.lens[0], probs.lens[1], probs.lens[2]);
    check(c.blank >= 0 && (c.blank as usize) < a, "CTC: blank label out of range")?;
    // SAFETY: the caller's.
    let (ll, il) = unsafe { (ints(h, label_lengths, n)?, ints(h, input_lengths, n)?) };
    check(ll.iter().all(|&l| l >= 0) && il.iter().all(|&l| l >= 0), "CTC: negative length")?;
    let total: usize = ll.iter().map(|&l| l as usize).sum();
    // SAFETY: the caller's: the labels of all sequences, one after another.
    let mut lab = unsafe { ints(h, labels, total)? };
    let mut at = 0;
    for (&l, &i) in ll.iter().zip(&il) {
        let seq = &lab[at..at + l as usize];
        check(seq.iter().all(|&x| x >= 0 && (x as usize) < a && x != c.blank), "CTC: label out of range")?;
        let repeats = seq.windows(2).filter(|w| w[0] == w[1]).count() as c_int;
        check(l + repeats <= i, "CTC: label sequence longer than its input")?;
        check(i as usize <= t, "CTC: input length past the time steps")?;
        at += l as usize;
    }
    for x in &mut lab {
        *x = if *x == 0 {
            c.blank
        } else if *x == c.blank {
            0
        } else {
            *x
        };
    }
    Ok(Labels { labels: lab, label_lengths: ll, input_lengths: il })
}

/// cuDNN's packed T, N, A descriptor of `probs`'s shape.
fn packed(probs: &TensorDesc) -> R<(TensorDesc, cudnn::Tensor)> {
    let p = TensorDesc::packed(miopenFloat, &probs.lens)?;
    let d = cudnn::Tensor::with(&p.lens, &p.strides, cudnn::dt::FLOAT)?;
    Ok((p, d))
}

fn cudnn_workspace(h: &mut Handle, probs: &TensorDesc, l: &Labels) -> R<usize> {
    let d = cudnn_ctc()?;
    let (_, pd) = packed(probs)?;
    let f = d.0;
    let ch = h.cudnn()?;
    let mut size = 0;
    call!(f.cudnnGetCTCLossWorkspaceSize(
        ch,
        pd.0,
        pd.0,
        l.labels.as_ptr(),
        l.label_lengths.as_ptr(),
        l.input_lengths.as_ptr(),
        0,
        d.1,
        &mut size
    ))?;
    Ok(size)
}

/// The loss of each batch element in `losses`, and its gradient in `grads` (when not 0).
#[allow(clippy::too_many_arguments)]
fn ctc_loss(
    h: &mut Handle,
    c: &Ctc,
    probs: &TensorDesc,
    pp: u64,
    l: &Labels,
    losses: u64,
    grads: &TensorDesc,
    gp: u64,
    ws: u64,
    ws_size: usize,
) -> R {
    check(probs.dtype == miopenFloat && grads.dtype == miopenFloat, "CTC: float data only")?;
    check(grads.lens == probs.lens, "CTC: gradients differ from probabilities")?;
    check(pp != 0 && losses != 0 && gp != 0, "CTC: null data")?;
    let need = cudnn_workspace(h, probs, l)?;
    let own;
    let ws = if ws != 0 && ws_size >= need {
        ws
    } else {
        own = h.scratch(need)?;
        own.ptr
    };
    let (pk, pd) = packed(probs)?;
    let bytes = pk.bytes();
    let (input, grad, lengths) = (h.scratch(bytes)?, h.scratch(bytes)?, h.scratch(l.input_lengths.len() * 4)?);
    let lb: Vec<u8> = l.input_lengths.iter().flat_map(|v| v.to_ne_bytes()).collect();
    h.upload(lengths.ptr, &lb)?;
    h.zero(grad.ptr, bytes)?;
    let (pi, gi) = (TensorInfo::of(probs)?, TensorInfo::of(grads)?);
    let (blank, of_probs) = (c.blank, c_int::from(!c.apply_softmax));
    // SAFETY: the probabilities' device memory and a packed buffer of their size.
    unsafe {
        launch(&CTC, h, "ctc_in", linear(pi.numel()), &zlocm_kernels::args![pi, pp, input.ptr, blank, of_probs])
    }?;
    let d = cudnn_ctc()?;
    let f = d.0;
    let ch = h.cudnn()?;
    call!(f.cudnnCTCLoss(
        ch,
        pd.0,
        input.ptr as *const c_void,
        l.labels.as_ptr(),
        l.label_lengths.as_ptr(),
        l.input_lengths.as_ptr(),
        losses as *mut c_void,
        pd.0,
        grad.ptr as *mut c_void,
        0,
        d.1,
        ws as *mut c_void,
        need
    ))?;
    // SAFETY: the gradients' device memory, cuDNN's packed gradient and the device input lengths.
    unsafe {
        launch(
            &CTC,
            h,
            "ctc_out",
            linear(gi.numel()),
            &zlocm_kernels::args![gi, gp, grad.ptr, pi, pp, blank, of_probs, lengths.ptr],
        )
    }?;
    // The temporaries are freed in stream order; the host label arrays must outlive cuDNN's reading them, which
    // happens before cudnnCTCLoss returns.
    Ok(())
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
        check(blank >= 0, "CTC: negative blank label")?;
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
    algo: miopenCTCLossAlgo_t::Type,
    d: miopenCTCLossDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let (h, c, pd, gd) = (handle(h)?, ctc(d)?, tensor(probs_desc)?, tensor(grads_desc)?);
        check(algo == 0, "CTC: algorithm")?;
        check(gd.lens == pd.lens, "CTC: gradients differ from probabilities")?;
        // SAFETY: the arrays hold the batch's labels and lengths (the API's contract).
        let l = unsafe { labels(h, c, pd, labels_p, label_lengths, input_lengths)? };
        *deref(size)? = cudnn_workspace(h, pd, &l)?;
        Ok(())
    })())
}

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
    algo: miopenCTCLossAlgo_t::Type,
    d: miopenCTCLossDescriptor_t,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    status((|| {
        let (h, c, pd, gd) = (handle(h)?, ctc(d)?, tensor(probs_desc)?, tensor(grads_desc)?);
        check(algo == 0, "CTC: algorithm")?;
        // SAFETY: as `miopenGetCTCLossWorkspaceSize`.
        let l = unsafe { labels(h, c, pd, labels_p, label_lengths, input_lengths)? };
        h.timed(|h| ctc_loss(h, c, pd, addr(probs), &l, addr(losses), gd, addr(grads), addr(ws), ws_size))
    })())
}
