//! MIOpen's dropout: XORWOW generator states in the program's states buffer, a one-byte mask per element in the
//! reserve space, kept elements scaled by 1 / (1 - dropout) (`ops_dropout.cu`; cuDNN's reserve space is opaque and
//! cannot be reused as MIOpen's `use_mask` asks). The states buffer also holds cuDNN's dropout states after
//! MIOpen's, so that a descriptor carries a cuDNN dropout descriptor for the RNNs (`cudnn_dropout`).

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, suffix};
use crate::object::{self, Kind};
use crate::ops::{DROPOUT, addr};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_float, c_ulonglong, c_void};
use zlocm_dnn_sys::miopenRNGType_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

cudnn_fns! {
    pub struct Fns {
        fn cudnnCreateDropoutDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnDestroyDropoutDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnDropoutGetStatesSize(h: cudnn::Handle, size: *mut usize) -> CudnnStatus;
        fn cudnnSetDropoutDescriptor(d: Desc, h: cudnn::Handle, dropout: c_float, states: *mut c_void, size: usize,
            seed: c_ulonglong) -> CudnnStatus;
        fn cudnnRestoreDropoutDescriptor(d: Desc, h: cudnn::Handle, dropout: c_float, states: *mut c_void,
            size: usize, seed: c_ulonglong) -> CudnnStatus;
    }
}

/// Generator states (threads) of MIOpen's dropout.
pub const STATES: usize = 16384;
/// Bytes of one generator state (`struct Xorwow` of `ops_dropout.cu`).
const STATE_BYTES: usize = 24;
/// Where cuDNN's states start in the states buffer.
const CUDNN_OFFSET: usize = (STATES * STATE_BYTES).next_multiple_of(256);

/// A MIOpen dropout descriptor and its cuDNN counterpart (made on first use).
#[derive(Debug)]
pub struct Dropout {
    pub dropout: f32,
    pub states: u64,
    pub states_size: usize,
    pub seed: u64,
    pub use_mask: bool,
    pub state_evo: bool,
    pub rng_mode: u32,
    cudnn: Desc,
}

impl Kind for Dropout {
    const TAG: u64 = 0x7a6c_6f63_6d64_726f;
}

impl Default for Dropout {
    fn default() -> Self {
        Self {
            dropout: 0.0,
            states: 0,
            states_size: 0,
            seed: 0,
            use_mask: false,
            state_evo: false,
            rng_mode: MIOPEN_RNG_PSEUDO_XORWOW,
            cudnn: std::ptr::null_mut(),
        }
    }
}

impl Drop for Dropout {
    fn drop(&mut self) {
        if !self.cudnn.is_null()
            && let Ok(f) = Fns::get()
        {
            // SAFETY: a descriptor this value owns.
            unsafe { (f.cudnnDestroyDropoutDescriptor)(self.cudnn) };
        }
    }
}

fn dropout<'a>(d: miopenDropoutDescriptor_t) -> R<&'a Dropout> {
    object::get::<Dropout, _>(d)
}

/// The states buffer's bytes: MIOpen's generator states, then cuDNN's dropout states.
pub fn states_size(h: &mut Handle) -> R<usize> {
    let f = Fns::get()?;
    let ch = h.cudnn()?;
    let mut size = 0;
    call!(f.cudnnDropoutGetStatesSize(ch, &mut size))?;
    Ok(CUDNN_OFFSET + size)
}

impl Dropout {
    /// MIOpen's generator states in the buffer.
    fn generators(&self) -> usize {
        (self.states_size / STATE_BYTES).min(STATES)
    }

    /// Sets (`restore` false: initializing cuDNN's states) or restores the cuDNN descriptor over the cuDNN part of the
    /// states buffer; without room for cuDNN's states, it has none (dropout then fails in cuDNN's RNNs only).
    fn set_cudnn(&mut self, h: &mut Handle, restore: bool) -> R {
        let f = Fns::get()?;
        if self.cudnn.is_null() {
            let mut d = std::ptr::null_mut();
            call!(f.cudnnCreateDropoutDescriptor(&mut d))?;
            self.cudnn = d;
        }
        let ch = h.cudnn()?;
        let mut need = 0;
        call!(f.cudnnDropoutGetStatesSize(ch, &mut need))?;
        let (p, size) = if self.states != 0 && self.states_size >= CUDNN_OFFSET + need {
            ((self.states + CUDNN_OFFSET as u64) as *mut c_void, self.states_size - CUDNN_OFFSET)
        } else {
            (std::ptr::null_mut(), 0)
        };
        if p.is_null() {
            // cuDNN takes no states for a descriptor only RNN inference without dropout reads.
            let _ = call!(f.cudnnSetDropoutDescriptor(self.cudnn, ch, self.dropout, p, size, self.seed));
            return Ok(());
        }
        if restore {
            call!(f.cudnnRestoreDropoutDescriptor(self.cudnn, ch, self.dropout, p, size, self.seed))
        } else {
            call!(f.cudnnSetDropoutDescriptor(self.cudnn, ch, self.dropout, p, size, self.seed))
        }
    }
}

/// The cuDNN dropout descriptor of `d` (for cuDNN's RNNs), made over its states on first use; owned by `d`.
#[allow(dead_code, reason = "used by the RNNs")]
pub fn cudnn_dropout(d: miopenDropoutDescriptor_t, h: &mut Handle) -> R<Desc> {
    let dd = object::get_mut::<Dropout, _>(d)?;
    if dd.cudnn.is_null() {
        dd.set_cudnn(h, true)?;
    }
    Ok(dd.cudnn)
}

/// `y = mask * x / (1 - dropout)`: the mask drawn from the descriptor's generators (and written to `reserve` when
/// not 0), or read from `reserve` when the descriptor's `use_mask` is set (`use_mask` here).
#[allow(clippy::too_many_arguments)]
pub fn dropout_apply(
    h: &mut Handle,
    d: &Dropout,
    noise: &TensorDesc,
    x: &TensorDesc,
    xp: u64,
    y: &TensorDesc,
    yp: u64,
    reserve: u64,
    reserve_size: usize,
) -> R {
    check(xp != 0 && yp != 0, "null data")?;
    check(x.lens.len() == y.lens.len() && x.lens.len() <= 5, "dropout: 1 to 5 dimensions alike")?;
    check(x.elements() == y.elements(), "dropout: element counts differ")?;
    check(x.elements() == noise.elements() && x.lens.len() == noise.lens.len(), "dropout: irregular noise shape")?;
    check(x.dtype == y.dtype, "dropout: data types differ")?;
    check((0.0..=1.0).contains(&d.dropout), "dropout: invalid rate")?;
    let n = x.elements();
    check(
        !((reserve != 0 || d.use_mask) && reserve_size < n) && !(d.use_mask && reserve == 0),
        "dropout: reserve space too small",
    )?;
    let threads = n.div_ceil(256).min(STATES / 256) * 256;
    check(d.use_mask || (d.states != 0 && d.generators() >= threads), "dropout: states too small")?;
    let scale = if d.dropout == 1.0 { 0.0f32 } else { 1.0 / (1.0 - d.dropout) };
    // Lengths of y with x's (element counts agree, as MIOpen's squashed tensors).
    let xi = TensorInfo::of(x)?;
    let yi = if x.lens == y.lens { TensorInfo::of(y)? } else { TensorInfo::new(&[n], &[1])? };
    let xi = if x.lens == y.lens { xi } else { TensorInfo::new(&[n], &[1])? };
    let name = format!("dropout{}", suffix(x.dtype)?);
    let (states, threads_i, rate) = (if d.use_mask { 0 } else { d.states }, threads as i64, d.dropout);
    let (use_mask, evolve) = (i32::from(d.use_mask), i32::from(d.state_evo));
    // SAFETY: the tensors' device memory; `reserve` holds a byte per element, the states `threads` generators.
    unsafe {
        launch(
            &DROPOUT,
            h,
            &name,
            Shape::linear(threads as u64, 256),
            &zlocm_kernels::args![xi, xp, yi, yp, reserve, states, threads_i, rate, scale, use_mask, evolve],
        )
    }
}

pub fn miopenCreateDropoutDescriptor(d: Option<&mut miopenDropoutDescriptor_t>) -> Status {
    status(object::create(d, Dropout::default()))
}

pub unsafe fn miopenDestroyDropoutDescriptor(d: miopenDropoutDescriptor_t) -> Status {
    status(object::destroy::<Dropout, _>(d))
}

pub unsafe fn miopenDropoutGetStatesSize(h: miopenHandle_t, size: Option<&mut usize>) -> Status {
    status((|| {
        let h = handle(h)?;
        *deref(size)? = states_size(h)?;
        Ok(())
    })())
}

/// A byte of mask per element.
pub unsafe fn miopenDropoutGetReserveSpaceSize(x_desc: miopenTensorDescriptor_t, size: Option<&mut usize>) -> Status {
    status((|| {
        *deref(size)? = tensor(x_desc)?.elements();
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
unsafe fn set(
    d: miopenDropoutDescriptor_t,
    h: miopenHandle_t,
    rate: f32,
    states: *mut c_void,
    size: usize,
    seed: c_ulonglong,
    use_mask: bool,
    state_evo: bool,
    rng_mode: miopenRNGType_t::Type,
    restore: bool,
) -> Status {
    status((|| {
        let h = handle(h)?;
        check(rng_mode == MIOPEN_RNG_PSEUDO_XORWOW, "dropout: RNG mode")?;
        check((0.0..=1.0).contains(&rate), "dropout: invalid rate")?;
        let dd = object::get_mut::<Dropout, _>(d)?;
        dd.dropout = rate;
        dd.states = addr(states);
        dd.states_size = if states.is_null() { 0 } else { size };
        dd.seed = seed;
        dd.use_mask = use_mask;
        dd.state_evo = state_evo;
        dd.rng_mode = rng_mode;
        h.timed(|h| {
            let n = dd.generators();
            if !restore && n > 0 {
                let (p, n64) = (dd.states, n as i64);
                // SAFETY: the states buffer holds `n` generators.
                unsafe {
                    launch(
                        &DROPOUT,
                        h,
                        "dropout_init",
                        Shape::linear(n as u64, 256),
                        &zlocm_kernels::args![p, seed, n64],
                    )
                }?;
            }
            dd.set_cudnn(h, restore)
        })
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSetDropoutDescriptor(
    d: miopenDropoutDescriptor_t,
    h: miopenHandle_t,
    rate: f32,
    states: *mut c_void,
    size: usize,
    seed: c_ulonglong,
    use_mask: bool,
    state_evo: bool,
    rng_mode: miopenRNGType_t::Type,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe { set(d, h, rate, states, size, seed, use_mask, state_evo, rng_mode, false) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRestoreDropoutDescriptor(
    d: miopenDropoutDescriptor_t,
    h: miopenHandle_t,
    rate: f32,
    states: *mut c_void,
    size: usize,
    seed: c_ulonglong,
    use_mask: bool,
    state_evo: bool,
    rng_mode: miopenRNGType_t::Type,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe { set(d, h, rate, states, size, seed, use_mask, state_evo, rng_mode, true) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetDropoutDescriptor(
    d: miopenDropoutDescriptor_t,
    h: miopenHandle_t,
    rate: Option<&mut f32>,
    states: Option<&mut *mut c_void>,
    seed: Option<&mut c_ulonglong>,
    use_mask: Option<&mut bool>,
    state_evo: Option<&mut bool>,
    rng_mode: Option<&mut miopenRNGType_t::Type>,
) -> Status {
    status((|| {
        handle(h)?;
        let dd = dropout(d)?;
        *deref(rate)? = dd.dropout;
        *deref(states)? = dd.states as *mut c_void;
        *deref(seed)? = dd.seed;
        *deref(use_mask)? = dd.use_mask;
        *deref(state_evo)? = dd.state_evo;
        *deref(rng_mode)? = dd.rng_mode;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenDropoutForward(
    h: miopenHandle_t,
    d: miopenDropoutDescriptor_t,
    noise: miopenTensorDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    reserve: *mut c_void,
    reserve_size: usize,
) -> Status {
    status((|| {
        let (h, dd, nd, xd, yd) = (handle(h)?, dropout(d)?, tensor(noise)?, tensor(x_desc)?, tensor(y_desc)?);
        h.timed(|h| dropout_apply(h, dd, nd, xd, addr(x), yd, addr(y), addr(reserve), reserve_size))
    })())
}

/// The forward's mask applied to dy: read from the reserve space, or drawn again from the same generators.
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenDropoutBackward(
    h: miopenHandle_t,
    d: miopenDropoutDescriptor_t,
    noise: miopenTensorDescriptor_t,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    reserve: *mut c_void,
    reserve_size: usize,
) -> Status {
    status((|| {
        let (h, dd, nd, dyd, dxd) = (handle(h)?, dropout(d)?, tensor(noise)?, tensor(dy_desc)?, tensor(dx_desc)?);
        // With a reserve space the backward reads the mask; without, it draws it again (states not evolved).
        let mut copy = Dropout { cudnn: std::ptr::null_mut(), ..*dd };
        copy.use_mask = !reserve.is_null();
        copy.state_evo = false;
        h.timed(|h| dropout_apply(h, &copy, nd, dyd, addr(dy), dxd, addr(dx), addr(reserve), reserve_size))
    })())
}
