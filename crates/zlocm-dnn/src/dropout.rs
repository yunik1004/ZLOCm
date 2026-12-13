//! MIOpen's dropout (`dropout_api.cpp`, `ocl/dropoutocl.cpp`, `kernels/MIOpenDropoutHIP.cpp` of MIOpen 7.2.4): the
//! states buffer holds rocRAND XORWOW states (`rocrand_state_xorwow`, 40 bytes) as `rocrand_init(seed, i, 0)` makes
//! them, the reserve space one byte of mask per element, and `DropoutKernel`'s walk over the tensors squashed to 5
//! dimensions decides which state draws which element's mask (`ops_dropout.cu`). The RNNs call `dropout_apply` with
//! offsets into their reserve space, as MIOpen's `Dropout` takes them.

use crate::entry::{BAD_PARM, R, Status, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::launch;
use crate::object::{self, Kind};
use crate::ops::{DROPOUT, addr};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_ulonglong, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenRNGType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

/// `MAX_PRNG_STATE` of MIOpen's `dropout.hpp`: the most generator states (threads) a dropout uses.
pub const MAX_PRNG_STATE: usize = 256 * 64;
/// `MAX_WORKITEM_NUM`: the most threads of a dropout reading its mask.
const MAX_WORKITEM_NUM: usize = 256 * 4096;
/// `sizeof(rocrand_state_xorwow)` of ROCm 7.2.4's rocRAND, whose state keeps the Box-Muller values (a double and a
/// float before the XORWOW words).
pub const STATE_BYTES: usize = 40;

/// A MIOpen dropout descriptor (`DropoutDescriptor`'s fields).
#[derive(Clone, Copy, Debug)]
pub struct Dropout {
    pub dropout: f32,
    pub states: u64,
    pub states_size: usize,
    pub seed: u64,
    pub use_mask: bool,
    pub state_evo: bool,
    pub rng_mode: u32,
}

impl Kind for Dropout {
    const TAG: u64 = 0x7a6c_6f63_6d64_726f;
    // MIOpenDriver reads MIOpen's object in place (`miopen::deref(dropoutDesc).stateSizeInBytes`).
    const HEAD: usize = size_of::<crate::cxx::CxxDropout>();
    fn head_push(&self, head: *mut u8) {
        // SAFETY: `object` gives the head's memory.
        unsafe { crate::cxx::CxxDropout::write(head.cast(), self) }
    }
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
        }
    }
}

/// The dropout descriptor `d`.
pub fn dropout<'a>(d: miopenDropoutDescriptor_t) -> R<&'a Dropout> {
    object::get::<Dropout, _>(d)
}

/// Fails with `miopenStatusUnknownError` unless `c`: MIOpen's `MIOPEN_THROW(what)` at `ocl/dropoutocl.cpp:line`.
fn throw(c: bool, line: u32, what: &str) -> R {
    if c {
        return Ok(());
    }
    Err(crate::errors::throw(miopenStatusUnknownError, "ocl/dropoutocl.cpp", line, what))
}

/// Lengths and strides of `x` and `y` in 5 dimensions, the dimensions both store contiguously merged into the last
/// (`SquashPairedTensor`).
#[allow(clippy::type_complexity)]
fn squash(x: &TensorDesc, y: &TensorDesc) -> R<([usize; 5], [usize; 5], [usize; 5], [usize; 5])> {
    throw(x.lens == y.lens, 58, "Input/Output tensor lengths do not match")?;
    let (xl, xs, yl, ys) = (&x.lens, &x.strides, &y.lens, &y.strides);
    let (mut il, mut is, mut ol, mut os) = ([1usize; 5], [1usize; 5], [1usize; 5], [1usize; 5]);
    il[4] = xl[xl.len() - 1];
    is[4] = xs[xs.len() - 1];
    ol[4] = yl[yl.len() - 1];
    os[4] = ys[ys.len() - 1];
    let (mut xl_i, mut yl_i) = (xl.len() as isize - 2, yl.len() as isize - 2);
    let (mut xs_i, mut ys_i) = (xs.len() as isize - 2, ys.len() as isize - 2);
    let (mut il_i, mut ol_i, mut is_i, mut os_i) = (4isize, 4isize, 3isize, 3isize);
    while xl_i >= 0
        && xs[xs_i as usize] == xl[(xl_i + 1) as usize] * xs[(xs_i + 1) as usize]
        && ys[ys_i as usize] == yl[(yl_i + 1) as usize] * ys[(ys_i + 1) as usize]
    {
        il[il_i as usize] *= xl[xl_i as usize];
        ol[ol_i as usize] *= yl[yl_i as usize];
        xl_i -= 1;
        yl_i -= 1;
        xs_i -= 1;
        ys_i -= 1;
    }
    if xl_i < 0 && is_i >= 0 {
        is[is_i as usize] = il[il_i as usize];
        os[os_i as usize] = ol[ol_i as usize];
        is_i -= 1;
        os_i -= 1;
    } else if xl_i >= 0 {
        il_i -= 1;
        ol_i -= 1;
        while xl_i >= 0 && il_i >= 0 {
            il[il_i as usize] = xl[xl_i as usize];
            is[is_i as usize] = xs[xs_i as usize];
            il_i -= 1;
            is_i -= 1;
            xl_i -= 1;
            xs_i -= 1;
        }
        while yl_i >= 0 && ol_i >= 0 {
            ol[ol_i as usize] = yl[yl_i as usize];
            os[os_i as usize] = ys[ys_i as usize];
            ol_i -= 1;
            os_i -= 1;
            yl_i -= 1;
            ys_i -= 1;
        }
    }
    while is_i >= 0 {
        is[is_i as usize] = is[(is_i + 1) as usize] * il[(is_i + 1) as usize];
        is_i -= 1;
    }
    while os_i >= 0 {
        os[os_i as usize] = os[(os_i + 1) as usize] * ol[(os_i + 1) as usize];
        os_i -= 1;
    }
    throw(il == ol, 117, "Input/Output tensor lengths do not match")?;
    Ok((il, is, ol, os))
}

/// MIOpen's `DropoutDescriptor::Dropout`: `y = mask * x / (1 - dropout)`, element offsets `in_offset` and
/// `out_offset` into x and y and a byte offset `rsv_offset` into the reserve space. The forward draws the mask
/// (written to the reserve space when there is one) unless the descriptor's `use_mask` reads it; the backward reads
/// it from the reserve space, or draws it again without one.
///
/// Each index of the walk is one element (`RD_BLCK` 1) and `y` is `kept ? x * (T)scale : 0` in x's type T, for
/// float, half, double, int8 and int32; bfloat16 and the 8-bit float types, which `MIOpenDropoutHIP.cpp` names no
/// type for (`GetDataType`'s "bfloat16", "float8_fnuz"), fail to build: `miopenStatusUnknownError`. Two deliberate
/// differences (ARCHITECTURE.md): MIOpen 7.2.4 reads two elements per index where the squashed third length is
/// even (`dropoutocl.cpp:256`) while still decomposing the index one element at a time, so neighbouring threads
/// race on the same elements and the last part of the tensor is never written; and it builds the kernel for
/// float arithmetic (`MIOPEN_USE_FP32`) for every type but half, reading double, int8 and int32 data as floats.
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
    offsets: [usize; 3],
    is_backward: bool,
) -> R {
    if xp == 0 || yp == 0 {
        return Err(crate::errors::throw(BAD_PARM, "ocl/dropoutocl.cpp", 183, ""));
    }
    throw(x.lens.len() == y.lens.len(), 188, "Input/Output dimension does not match")?;
    throw(x.lens.len() <= 5, 193, "Only support 1D to 5D tensors")?;
    throw(x.elements() == y.elements(), 198, "Input/Output element size does not match")?;
    throw(
        x.elements() == noise.elements() && x.lens.len() == noise.lens.len(),
        204,
        "Only support dropout with regular noise shape currently",
    )?;
    throw(x.dtype == y.dtype, 209, "Input/Output datatype does not match")?;
    throw((0.0..=1.0).contains(&d.dropout), 214, "Invalid dropout rate")?;
    let (use_rsvsp, use_prng) = (reserve != 0, reserve == 0);
    throw(
        !(((use_rsvsp || d.use_mask) && reserve_size < x.elements()) || (d.use_mask && reserve == 0)),
        223,
        "Insufficient reservespace size",
    )?;
    // `Dropout`'s numerics checks (`dropoutocl.cpp:234`, `465`), announced on stdout as MIOpen does.
    let numerics = crate::check_numerics::enabled();
    if numerics {
        println!("Dropout forward input numerics check at dropout rate {}", crate::log::g(f64::from(d.dropout)));
        crate::check_numerics::check(h, x, xp, true)?;
    }
    let name = match x.dtype {
        miopenHalf => "dropout_f16",
        miopenFloat => "dropout_f32",
        miopenDouble => "dropout_f64",
        miopenInt8 => "dropout_i8",
        miopenInt32 => "dropout_i32",
        _ => return Err(miopenStatusUnknownError),
    };
    let (il, is, _, os) = squash(x, y)?;
    let total_work: usize = il.iter().product();
    let max_wk_grp = if d.use_mask { MAX_WORKITEM_NUM } else { MAX_PRNG_STATE };
    let wk_grp_num = (max_wk_grp / 256).min(il.iter().product::<usize>().div_ceil(256));
    let states_num = d.states_size / STATE_BYTES;
    throw(states_num >= wk_grp_num * 256 || d.use_mask, 268, "Insufficient state size for parallel PRNG")?;
    // Backward: the mask comes from the reserve space when there is one (`USE_MASK = !use_prng`), and none is
    // written; forward: `USE_MASK` is the descriptor's, `USE_RSVSP` whether there is a reserve space.
    let (mask_mode, rsvsp) = if is_backward { (!use_prng, false) } else { (d.use_mask, use_rsvsp) };
    if wk_grp_num == 0 {
        return Ok(());
    }
    let scale: f32 = if d.dropout == 1.0 { 0.0 } else { 1.0 / (1.0 - d.dropout) };
    let u = |v: usize| v as u64;
    let [in_off, out_off, rsv_off] = offsets.map(u);
    let (states, rate, mm, rs) = (d.states, d.dropout, i32::from(mask_mode), i32::from(rsvsp));
    let (d1, d2, d3, d4) = (u(il[1]), u(il[2]), u(il[3]), u(il[4]));
    let (o0, o1, o2, o3, i0, i1, i2, i3) =
        (u(os[0]), u(os[1]), u(os[2]), u(os[3]), u(is[0]), u(is[1]), u(is[2]), u(is[3]));
    let tw = u(total_work);
    // SAFETY: the tensors' device memory, the states buffer of `states_num` states and the reserve space of
    // `reserve_size` bytes, as the checks above and MIOpen's contract say.
    let r = unsafe {
        launch(
            &DROPOUT,
            h,
            name,
            Shape::linear(u(wk_grp_num * 256), 256),
            &zlocm_kernels::args![
                states, rate, scale, d1, d2, d3, d4, yp, o0, o1, o2, o3, xp, i0, i1, i2, i3, reserve, tw, in_off,
                out_off, rsv_off, mm, rs
            ],
        )
    };
    r?;
    if numerics {
        println!("Dropout forward output numerics check at dropout rate {}", crate::log::g(f64::from(d.dropout)));
        crate::check_numerics::check(h, y, yp, false)?;
    }
    Ok(())
}

/// Writes `states_size / 40` rocRAND XORWOW states of `seed` into `states` (`InitPRNGState`).
fn init_states(h: &mut Handle, states: u64, states_size: usize, seed: u64) -> R {
    let n = (states_size / STATE_BYTES) as u64;
    let groups = (MAX_PRNG_STATE as u64 / 256).min(n.div_ceil(256));
    if groups == 0 {
        return Ok(());
    }
    // SAFETY: the states buffer holds `n` states (the caller's contract).
    unsafe {
        launch(&DROPOUT, h, "dropout_init", Shape::linear(groups * 256, 256), &zlocm_kernels::args![states, seed, n])
    }
}

pub fn miopenCreateDropoutDescriptor(d: Option<&mut miopenDropoutDescriptor_t>) -> Status {
    status(object::create(d, Dropout::default()))
}

pub unsafe fn miopenDestroyDropoutDescriptor(d: miopenDropoutDescriptor_t) -> Status {
    status(object::destroy::<Dropout, _>(d))
}

/// `min(MAX_PRNG_STATE, GetImage3dMaxWidth())` states; the width is the device's largest grid, past 2^30.
pub unsafe fn miopenDropoutGetStatesSize(h: miopenHandle_t, size: Option<&mut usize>) -> Status {
    status((|| {
        handle(h)?;
        *deref(size)? = MAX_PRNG_STATE * STATE_BYTES;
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

/// The descriptor's fields set as given; MIOpen checks none of them.
fn fields(
    rate: f32,
    states: *mut c_void,
    size: usize,
    seed: u64,
    use_mask: bool,
    state_evo: bool,
    rng: u32,
) -> Dropout {
    Dropout { dropout: rate, states: addr(states), states_size: size, seed, use_mask, state_evo, rng_mode: rng }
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
    status((|| {
        *object::update::<Dropout, _>(d)? = fields(rate, states, size, seed, use_mask, state_evo, rng_mode);
        let h = handle(h)?;
        h.timed(|h| init_states(h, addr(states), size, seed))
    })())
}

/// The fields set as given, the states left as they are.
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRestoreDropoutDescriptor(
    d: miopenDropoutDescriptor_t,
    _h: miopenHandle_t,
    rate: f32,
    states: *mut c_void,
    size: usize,
    seed: c_ulonglong,
    use_mask: bool,
    state_evo: bool,
    rng_mode: miopenRNGType_t::Type,
) -> Status {
    status((|| {
        *object::update::<Dropout, _>(d)? = fields(rate, states, size, seed, use_mask, state_evo, rng_mode);
        Ok(())
    })())
}

/// As MIOpen's, `states` receives the address of the descriptor's states pointer (`&pstates`), not the pointer.
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetDropoutDescriptor(
    d: miopenDropoutDescriptor_t,
    _h: miopenHandle_t,
    rate: Option<&mut f32>,
    states: Option<&mut *mut c_void>,
    seed: Option<&mut c_ulonglong>,
    use_mask: Option<&mut bool>,
    state_evo: Option<&mut bool>,
    rng_mode: Option<&mut miopenRNGType_t::Type>,
) -> Status {
    status((|| {
        let dd = object::get::<Dropout, _>(d)?;
        *deref(rate)? = dd.dropout;
        // `pstates` of MIOpen's object at the descriptor's head (`dropout.hpp:63`).
        *deref(states)? = d.cast::<u8>().wrapping_add(8).cast();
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
        let (dd, nd, xd, yd) = (dropout(d)?, tensor(noise)?, tensor(x_desc)?, tensor(y_desc)?);
        let h = handle(h)?;
        h.timed(|h| dropout_apply(h, dd, nd, xd, addr(x), yd, addr(y), addr(reserve), reserve_size, [0; 3], false))
    })())
}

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
        let (dd, nd, dyd, dxd) = (dropout(d)?, tensor(noise)?, tensor(dy_desc)?, tensor(dx_desc)?);
        let h = handle(h)?;
        h.timed(|h| dropout_apply(h, dd, nd, dyd, addr(dy), dxd, addr(dx), addr(reserve), reserve_size, [0; 3], true))
    })())
}
