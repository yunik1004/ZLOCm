//! MIOpen pooling over 2 or 3 spatial dimensions, max and average (padding excluded or included), on the kernels
//! of `ops_pool.cu`, which compute as MIOpen 7.2.4's; max pooling's backward reads the indices the forward saved in
//! MIOpen's workspace (within the window, or within the image, each of the descriptor's index type).

use crate::cudnn;
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear, suffix};
use crate::object::{self, Kind};
use crate::ops::{POOL, addr, factor};
use crate::tensor::{TensorDesc, slice, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenIndexType_t::*;
use zlocm_dnn_sys::miopenPoolingMode_t::*;
use zlocm_dnn_sys::miopenPoolingWorkspaceIndexMode_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen pooling descriptor: the window, padding and strides of each spatial dimension.
#[derive(Clone, Debug, PartialEq)]
pub struct Pooling {
    pub mode: u32,
    pub window: Vec<c_int>,
    pub pads: Vec<c_int>,
    pub strides: Vec<c_int>,
    pub index_type: u32,
    pub index_mode: u32,
}

impl Kind for Pooling {
    const TAG: u64 = 0x7a6c_6f63_6d70_6f6c;
    // MIOpenDriver assigns MIOpen's object in place (`miopen::deref(poolDesc) = PoolingDescriptor(...)`).
    const HEAD: usize = size_of::<crate::cxx::CxxPooling>();
    fn head_init(head: *mut u8) {
        // SAFETY: `object` gives the head's memory.
        unsafe { crate::cxx::CxxPooling::write(head.cast(), &Pooling::default(), false) }
    }
    fn head_push(&self, head: *mut u8) {
        // SAFETY: a head `head_init` made.
        unsafe { crate::cxx::CxxPooling::write(head.cast(), self, true) }
    }
    fn head_pull(&mut self, head: *const u8) {
        // SAFETY: a head `head_init` made.
        unsafe { (*head.cast::<crate::cxx::CxxPooling>()).read(self) }
    }
    fn head_drop(head: *mut u8) {
        // SAFETY: a head `head_init` made.
        unsafe { crate::cxx::CxxPooling::drop_at(head.cast()) }
    }
}

impl Default for Pooling {
    fn default() -> Self {
        Self {
            mode: miopenPoolingMax,
            window: vec![],
            pads: vec![],
            strides: vec![],
            index_type: miopenIndexUint8,
            index_mode: miopenPoolingWorkspaceIndexMask,
        }
    }
}

/// `struct Pool` of `ops_pool.cu`.
#[repr(C)]
#[derive(Clone, Copy)]
struct PoolArgs {
    k: [c_int; 3],
    pad: [c_int; 3],
    stride: [c_int; 3],
}

/// Bytes of one index of the MIOpen index type `t`.
pub fn index_size(t: u32) -> usize {
    match t {
        miopenIndexUint8 => 1,
        miopenIndexUint16 => 2,
        miopenIndexUint32 => 4,
        _ => 8,
    }
}

fn index_max(t: u32) -> u64 {
    match t {
        miopenIndexUint8 => u64::from(u8::MAX),
        miopenIndexUint16 => u64::from(u16::MAX),
        miopenIndexUint32 => u64::from(u32::MAX),
        _ => u64::MAX,
    }
}

impl Pooling {
    fn new(mode: u32, window: &[c_int], pads: &[c_int], strides: &[c_int]) -> R<Self> {
        check(mode <= miopenPoolingAverageInclusive, "pooling mode")?;
        check(!window.is_empty() && window.len() <= 3, "pooling: 1 to 3 dimensions")?;
        check(window.iter().all(|&k| k > 0) && strides.iter().all(|&s| s > 0), "pooling: window or stride")?;
        check(pads.iter().all(|&p| p >= 0), "pooling: negative padding")?;
        Ok(Self {
            mode,
            window: window.to_vec(),
            pads: pads.to_vec(),
            strides: strides.to_vec(),
            index_type: miopenIndexUint8,
            index_mode: if window.len() == 3 {
                miopenPoolingWorkspaceIndexImage
            } else {
                miopenPoolingWorkspaceIndexMask
            },
        })
    }

    /// The output lengths for the input lengths `x`: N, C, then `max(1, (in + 2 pad - window) / stride + 1)`.
    pub fn output_lens(&self, x: &[usize]) -> R<Vec<usize>> {
        check(x.len() == self.window.len() + 2, "pooling: tensor and window dimensions differ")?;
        let mut out = x[..2].to_vec();
        for (i, &l) in x[2..].iter().enumerate() {
            let v =
                (l as i64 + 2 * i64::from(self.pads[i]) - i64::from(self.window[i])) / i64::from(self.strides[i]) + 1;
            out.push(v.max(1) as usize);
        }
        Ok(out)
    }

    /// Workspace bytes of the forward when it saves indices (`miopenPoolingGetWorkSpaceSizeV2`).
    pub fn workspace_size(&self, y: &TensorDesc) -> usize {
        if self.mode == miopenPoolingMax { y.elements() * index_size(self.index_type) } else { 0 }
    }

    fn args(&self) -> PoolArgs {
        let n = self.window.len();
        let mut a = PoolArgs { k: [1; 3], pad: [0; 3], stride: [1; 3] };
        a.k[3 - n..].copy_from_slice(&self.window);
        a.pad[3 - n..].copy_from_slice(&self.pads);
        a.stride[3 - n..].copy_from_slice(&self.strides);
        a
    }
}

fn pooling<'a>(d: miopenPoolingDescriptor_t) -> R<&'a Pooling> {
    object::get::<Pooling, _>(d)
}

/// The kernels' 5-dimensional view (N, C, D, H, W) of a 4- or 5-dimensional tensor.
fn info5(t: &TensorDesc) -> R<TensorInfo> {
    let (mut lens, mut strides) = (t.lens.clone(), t.strides.clone());
    if lens.len() == 4 {
        lens.insert(2, 1);
        strides.insert(2, 0);
    }
    TensorInfo::new(&lens, &strides)
}

fn check_shapes(p: &Pooling, x: &TensorDesc, y: &TensorDesc) -> R {
    // projects/miopen/src/pooling.cpp:308-315, 397-404: a MIOPEN_THROW without a status.
    unknown(x.lens.len() == 4 || x.lens.len() == 5, "pooling: unsupported pooling dimension")?;
    check(x.lens.len() == p.window.len() + 2, "pooling: tensor and window dimensions differ")?;
    check(x.lens[..2] == y.lens[..2], "pooling: x and y differ")?;
    // The solvers' types (solver/pooling/*.cpp `IsApplicable`): float or half, x's and y's the same.
    if x.dtype != y.dtype || !matches!(x.dtype, miopenDataType_t::miopenFloat | miopenDataType_t::miopenHalf) {
        return Err(miopenStatus_t::miopenStatusNotImplemented);
    }
    Ok(())
}

/// Fails with `miopenStatusUnknownError` unless `c`: a `MIOPEN_THROW` without a status, or a standard exception.
fn unknown(c: bool, what: &str) -> R {
    check(c, what).map_err(|_| miopenStatus_t::miopenStatusUnknownError)
}

/// MIOpen's alpha 1 and beta 0 only (pooling.cpp:297-301, 383-387).
fn unit_factors(alpha: f32, beta: f32) -> R {
    unknown(alpha == 1.0 && beta == 0.0, "pooling: only alpha=1 and beta=0 is supported")
}

/// The kernels' mode: 0 max, 1 average excluding padding, 2 including it.
fn kernel_mode(p: &Pooling) -> i32 {
    match p.mode {
        miopenPoolingMax => 0,
        miopenPoolingAverage => 1,
        _ => 2,
    }
}

/// Bytes a lane of a wave may take as scratch (`TargetProperties::GetMaxWaveScratchSize` over the wave's 64 lanes,
/// target_properties.cpp:70-72), the private-memory limit of the tiled forward kernels.
const LANE_SCRATCH: usize = 256 * 4 * ((1 << 13) - 1) / 64;

fn up16(v: usize) -> usize {
    v.div_ceil(16) * 16
}

fn data_size(t: &TensorDesc) -> usize {
    if t.dtype == miopenDataType_t::miopenHalf { 2 } else { 4 }
}

/// Bytes of private memory MIOpenPooling.cpp's kernel takes (solver/pooling/forward2d.cpp:44-121).
fn fwd2d_private_memory(p: &Pooling, x: &TensorDesc, y: &TensorDesc) -> usize {
    let (kh, kw, sh) = (p.window[0] as usize, p.window[1] as usize, p.strides[0] as usize);
    let oh = y.lens[2];
    let mut tile1 = if oh <= 8 {
        1
    } else if oh <= 32 {
        4
    } else {
        8
    };
    if oh > 16 && oh % 32 > 16 {
        // prePow2 (pooling.hpp:39-47): the largest power of 2 not above.
        let v = (tile1 * sh).max(1);
        tile1 = (1usize << (usize::BITS - 1 - v.leading_zeros())).clamp(1, 16);
    }
    // bot_data[(tile1 - 1) * stride + window][window] of the data, res[tile1][1] of 4 bytes (the solver counts
    // half's accumulator as float whatever the mode).
    let bot = data_size(x) * ((tile1 - 1) * sh + kh) * kw;
    up16(bot) + up16(4 * tile1)
}

/// Bytes of private memory MIOpenPoolingND.cpp's kernel takes (solver/pooling/forwardNd.cpp:42-104): a tile of
/// 2 by 4 by 1 outputs.
fn fwdnd_private_memory(p: &Pooling, x: &TensorDesc) -> usize {
    let (k, s) = (&p.window, &p.strides);
    let tile = (s[0] as usize + k[0] as usize) * (3 * s[1] as usize + k[1] as usize) * k[2] as usize;
    up16(data_size(x) * tile)
}

/// Whether `a` and `b` are NCHW / NCDHW tensors (`IsPossibleLayout4D5D` strict, which the solvers that do not
/// transpose require).
fn ncdhw(a: &TensorDesc, b: &TensorDesc) -> bool {
    let order: &[usize] = if a.lens.len() == 4 { &[0, 1, 2, 3] } else { &[0, 1, 2, 3, 4] };
    crate::fusion::possible_layout(a, order, true) && crate::fusion::possible_layout(b, order, true)
}

/// The flags of `ops_pool.cu` for the forward solver MIOpen picks (pooling.cpp:54-61, the first applicable of
/// PoolingForward2d, PoolingForwardNd, PoolingForwardNaive and the two that transpose to NCDHW for the first two):
/// whether it runs the naive kernel. The workspace's indices are in the order of y's lengths whatever the solver.
fn forward_flags(p: &Pooling, x: &TensorDesc, y: &TensorDesc, save_index: bool) -> R<c_int> {
    let tiled = if x.lens.len() == 4 {
        fwd2d_private_memory(p, x, y) <= LANE_SCRATCH
    } else {
        fwdnd_private_memory(p, x) <= LANE_SCRATCH
            && !(p.mode == miopenPoolingMax && p.index_mode == miopenPoolingWorkspaceIndexMask && save_index)
    };
    match (tiled, ncdhw(x, y)) {
        (true, _) => Ok(0),
        (false, true) => Ok(1),
        (false, false) => Err(miopenStatus_t::miopenStatusNotImplemented),
    }
}

/// `y = pool(x)` as MIOpen 7.2.4's forward pooling kernels compute it (`kernels/ops_pool.cu`); max pooling saves its
/// indices in `ws` when `save_index`, which MIOpen requires to be non-null but does not measure (`ws_size` unread,
/// pooling.cpp:319-341).
#[allow(clippy::too_many_arguments)]
pub fn pooling_forward(
    h: &mut Handle,
    p: &Pooling,
    alpha: f32,
    x: &TensorDesc,
    xp: u64,
    beta: f32,
    y: &TensorDesc,
    yp: u64,
    save_index: bool,
    ws: u64,
    _ws_size: usize,
) -> R {
    unit_factors(alpha, beta)?;
    check_shapes(p, x, y)?;
    let ws = if p.mode == miopenPoolingMax && save_index {
        let limit: u64 = if p.index_mode == miopenPoolingWorkspaceIndexMask {
            p.window.iter().map(|&k| k as u64).product()
        } else {
            x.lens[2..].iter().map(|&l| l as u64).product()
        };
        unknown(limit < index_max(p.index_type), "pooling: index range not enough for max pooling bwd")?;
        unknown(ws != 0, "pooling: workspace cannot be null")?;
        ws
    } else {
        0
    };
    let (xi, yi, a) = (info5(x)?, info5(y)?, p.args());
    let (width, image) =
        (index_size(p.index_type) as c_int, c_int::from(p.index_mode == miopenPoolingWorkspaceIndexImage));
    let (mode, flags) = (kernel_mode(p), forward_flags(p, x, y, ws != 0)?);
    let name = format!("pool_fwd{}", suffix(x.dtype)?);
    let args = zlocm_kernels::args![xi, xp, yi, yp, a, mode, ws, width, image, flags];
    // SAFETY: the tensors' device memory; the workspace holds an index per element of y.
    unsafe { launch(&POOL, h, &name, linear(yi.numel()), &args) }
}

/// Bytes of local memory MIOpenPoolingBwd.cpp's kernels take (solver/pooling/backward2d.cpp:40-170): more than
/// 64 KiB leaves 2-dimensional pooling to MIOpenPoolingBwdND.cpp.
fn bwd2d_local_memory(p: &Pooling, x: &TensorDesc) -> usize {
    let (kh, kw, sh, sw) = (p.window[0] as usize, p.window[1] as usize, p.strides[0] as usize, p.strides[1] as usize);
    let w = x.lens[3];
    let max = p.mode == miopenPoolingMax;
    let (t0, t1) = if max {
        (
            if w > 8 && w <= 24 { 4 } else { 1 },
            if w <= 24 {
                1
            } else if w > 64 && w <= 96 {
                4
            } else {
                8
            },
        )
    } else {
        (1, 1)
    };
    let (g0, g1) = if !max {
        (8, 8)
    } else {
        match w {
            0..=8 => (8, 8),
            9..=16 => (4, 16),
            17..=24 => (8, 8),
            25..=32 => (32, 4),
            33..=64 => (8, 8),
            65..=96 => (16, 4),
            97..=128 => (16, 16),
            _ => (32, 4),
        }
    };
    let width = (g0 * t0 + kw + sw - 2) / sw;
    let height = (g1 * t1 + kh + sh - 2) / sh;
    let n = width * height;
    let up = |v: usize| v.div_ceil(16) * 16;
    let data = if x.dtype == miopenDataType_t::miopenHalf { 2 } else { 4 };
    if max { up(data * n) + up(index_size(p.index_type) * n) } else { up(data * n) }
}

/// `dx = pool'(dy)` as MIOpen 7.2.4's backward pooling kernels compute it (`kernels/ops_pool.cu`): max pooling sends
/// each gradient to the input the saved index in `ws` names (`y` and `x` unread, as MIOpen's); average pooling
/// spreads it over the window. Its solvers (`PoolingBackward2d`, `PoolingBackwardNd`) leave max pooling of 3
/// spatial dimensions, or of 2 past MIOpenPoolingBwd.cpp's local memory, with indices within the window unserved.
#[allow(clippy::too_many_arguments)]
pub fn pooling_backward(
    h: &mut Handle,
    p: &Pooling,
    alpha: f32,
    _y: &TensorDesc,
    _yp: u64,
    dy: &TensorDesc,
    dyp: u64,
    _x: &TensorDesc,
    _xp: u64,
    beta: f32,
    dx: &TensorDesc,
    dxp: u64,
    ws: u64,
) -> R {
    unit_factors(alpha, beta)?;
    check_shapes(p, dx, dy)?;
    let bwd2d = dx.lens.len() == 4 && bwd2d_local_memory(p, dx) <= 64 * 1024;
    let mode = kernel_mode(p);
    if mode == 0 {
        if !bwd2d && p.index_mode == miopenPoolingWorkspaceIndexMask {
            return Err(miopenStatus_t::miopenStatusNotImplemented);
        }
        check(ws != 0, "pooling: max pooling backward needs the forward's workspace")?;
    }
    let (dyi, dxi, a) = (info5(dy)?, info5(dx)?, p.args());
    let (width, image) =
        (index_size(p.index_type) as c_int, c_int::from(p.index_mode == miopenPoolingWorkspaceIndexImage));
    let fused = c_int::from(bwd2d);
    let name = format!("pool_bwd{}", suffix(dx.dtype)?);
    let args = zlocm_kernels::args![dyi, dyp, dxi, dxp, a, mode, ws, width, image, fused];
    // SAFETY: as `pooling_forward`.
    unsafe { launch(&POOL, h, &name, linear(dxi.numel()), &args) }
}

pub fn miopenCreatePoolingDescriptor(d: Option<&mut miopenPoolingDescriptor_t>) -> Status {
    status(object::create(d, Pooling::default()))
}

pub unsafe fn miopenDestroyPoolingDescriptor(d: miopenPoolingDescriptor_t) -> Status {
    status(object::destroy::<Pooling, _>(d))
}

pub unsafe fn miopenSetPoolingIndexType(d: miopenPoolingDescriptor_t, t: miopenIndexType_t::Type) -> Status {
    status((|| {
        check(t <= miopenIndexUint64, "index type")?;
        object::update::<Pooling, _>(d)?.index_type = t;
        Ok(())
    })())
}

pub unsafe fn miopenGetPoolingIndexType(
    d: miopenPoolingDescriptor_t,
    t: Option<&mut miopenIndexType_t::Type>,
) -> Status {
    status((|| {
        *deref(t)? = pooling(d)?.index_type;
        Ok(())
    })())
}

pub unsafe fn miopenSetPoolingWorkSpaceIndexMode(
    d: miopenPoolingDescriptor_t,
    m: miopenPoolingWorkspaceIndexMode_t::Type,
) -> Status {
    status((|| {
        check(m <= miopenPoolingWorkspaceIndexImage, "workspace index mode")?;
        object::update::<Pooling, _>(d)?.index_mode = m;
        Ok(())
    })())
}

pub unsafe fn miopenGetPoolingWorkSpaceIndexMode(
    d: miopenPoolingDescriptor_t,
    m: Option<&mut miopenPoolingWorkspaceIndexMode_t::Type>,
) -> Status {
    status((|| {
        *deref(m)? = pooling(d)?.index_mode;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSet2dPoolingDescriptor(
    d: miopenPoolingDescriptor_t,
    mode: miopenPoolingMode_t::Type,
    window_h: c_int,
    window_w: c_int,
    pad_h: c_int,
    pad_w: c_int,
    stride_h: c_int,
    stride_w: c_int,
) -> Status {
    status((|| {
        *object::update::<Pooling, _>(d)? =
            Pooling::new(mode, &[window_h, window_w], &[pad_h, pad_w], &[stride_h, stride_w])?;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGet2dPoolingDescriptor(
    d: miopenPoolingDescriptor_t,
    mode: Option<&mut miopenPoolingMode_t::Type>,
    window_h: Option<&mut c_int>,
    window_w: Option<&mut c_int>,
    pad_h: Option<&mut c_int>,
    pad_w: Option<&mut c_int>,
    stride_h: Option<&mut c_int>,
    stride_w: Option<&mut c_int>,
) -> Status {
    status((|| {
        let p = pooling(d)?;
        check(p.window.len() >= 2, "pooling: not set")?;
        *deref(mode)? = p.mode;
        *deref(window_h)? = p.window[0];
        *deref(window_w)? = p.window[1];
        *deref(pad_h)? = p.pads[0];
        *deref(pad_w)? = p.pads[1];
        *deref(stride_h)? = p.strides[0];
        *deref(stride_w)? = p.strides[1];
        Ok(())
    })())
}

pub unsafe fn miopenSetNdPoolingDescriptor(
    d: miopenPoolingDescriptor_t,
    mode: miopenPoolingMode_t::Type,
    n: c_int,
    window: *const c_int,
    pads: *const c_int,
    strides: *const c_int,
) -> Status {
    status((|| {
        // SAFETY: the arrays hold `n` ints (the API's contract).
        let (w, p, s) = unsafe { (slice(window, n)?, slice(pads, n)?, slice(strides, n)?) };
        *object::update::<Pooling, _>(d)? = Pooling::new(mode, w, p, s)?;
        Ok(())
    })())
}

/// Copies the first `n` of `src` to `dst` when `dst` is not null.
///
/// # Safety
/// A non-null `dst` has room for `n` ints.
unsafe fn copy_out(dst: *mut c_int, src: &[c_int], n: usize) {
    if !dst.is_null() {
        for (i, &v) in src.iter().take(n).enumerate() {
            // SAFETY: the caller's.
            unsafe { *dst.add(i) = v };
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetNdPoolingDescriptor(
    d: miopenPoolingDescriptor_t,
    requested: c_int,
    mode: Option<&mut miopenPoolingMode_t::Type>,
    n: Option<&mut c_int>,
    window: *mut c_int,
    pads: *mut c_int,
    strides: *mut c_int,
) -> Status {
    status((|| {
        let p = pooling(d)?;
        check(requested >= 0, "negative dimension count")?;
        if let Some(m) = mode {
            *m = p.mode;
        }
        if let Some(n) = n {
            *n = p.window.len() as c_int;
        }
        let r = requested as usize;
        // SAFETY: the arrays have room for `requested` ints (the API's contract).
        unsafe {
            copy_out(window, &p.window, r);
            copy_out(strides, &p.strides, r);
            copy_out(pads, &p.pads, r);
        }
        Ok(())
    })())
}

pub unsafe fn miopenGetPoolingForwardOutputDim(
    d: miopenPoolingDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    n: Option<&mut c_int>,
    c: Option<&mut c_int>,
    h: Option<&mut c_int>,
    w: Option<&mut c_int>,
) -> Status {
    status((|| {
        let (p, x) = (pooling(d)?, tensor(x_desc)?);
        check(x.lens.len() == 4, "pooling: 4 dimensions")?;
        let out = p.output_lens(&x.lens)?;
        let (n, c, h, w) = (deref(n)?, deref(c)?, deref(h)?, deref(w)?);
        let o = cudnn::ints(&out)?;
        (*n, *c, *h, *w) = (o[0], o[1], o[2], o[3]);
        Ok(())
    })())
}

pub unsafe fn miopenGetPoolingNdForwardOutputDim(
    d: miopenPoolingDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    dims: c_int,
    out: *mut c_int,
) -> Status {
    status((|| {
        let (p, x) = (pooling(d)?, tensor(x_desc)?);
        check(dims as usize == x.lens.len() && !out.is_null(), "pooling: output dimensions")?;
        let o = cudnn::ints(&p.output_lens(&x.lens)?)?;
        // SAFETY: `out` has room for `dims` ints (the API's contract).
        unsafe { copy_out(out, &o, o.len()) };
        Ok(())
    })())
}

pub unsafe fn miopenPoolingGetWorkSpaceSize(y_desc: miopenTensorDescriptor_t, size: Option<&mut usize>) -> Status {
    status((|| {
        *deref(size)? = tensor(y_desc)?.elements();
        Ok(())
    })())
}

pub unsafe fn miopenPoolingGetWorkSpaceSizeV2(
    d: miopenPoolingDescriptor_t,
    y_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        *deref(size)? = pooling(d)?.workspace_size(tensor(y_desc)?);
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenPoolingForward(
    h: miopenHandle_t,
    d: miopenPoolingDescriptor_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    do_backward: bool,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    status((|| {
        let (h, p, xd, yd) = (handle(h)?, pooling(d)?, tensor(x_desc)?, tensor(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        // `PoolingDescriptor::Forward`'s numerics checks (`pooling.cpp:302-365`).
        let inputs = [(xd, addr(x)), (yd, if be != 0.0 { addr(y) } else { 0 })];
        crate::check_numerics::around(h, &inputs, &[(yd, addr(y))], |h| {
            h.timed(|h| pooling_forward(h, p, al, xd, addr(x), be, yd, addr(y), do_backward, addr(ws), ws_size))
        })
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenPoolingBackward(
    h: miopenHandle_t,
    d: miopenPoolingDescriptor_t,
    alpha: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    ws: *mut c_void,
) -> Status {
    status((|| {
        let (h, p) = (handle(h)?, pooling(d)?);
        let (yd, dyd, xd, dxd) = (tensor(y_desc)?, tensor(dy_desc)?, tensor(x_desc)?, tensor(dx_desc)?);
        check(!dy.is_null() && !dx.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        // `PoolingDescriptor::Backward`'s numerics checks (`pooling.cpp:388-425`).
        let inputs = [(dyd, addr(dy)), (dxd, if be != 0.0 { addr(dx) } else { 0 })];
        crate::check_numerics::around(h, &inputs, &[(dxd, addr(dx))], |h| {
            h.timed(|h| {
                pooling_backward(h, p, al, yd, addr(y), dyd, addr(dy), xd, addr(x), be, dxd, addr(dx), addr(ws))
            })
        })
    })())
}
