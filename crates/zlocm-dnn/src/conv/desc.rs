//! MIOpen convolution descriptors: mode, padding, strides, dilations, transposed output padding, groups, find mode
//! and attributes, and the output shape they give (`GetForwardOutputTensor`).

use crate::cxx::CxxConv;
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::object::{self, Kind};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_int;
use zlocm_dnn_sys::miopenConvolutionAttrib_t::*;
use zlocm_dnn_sys::miopenConvolutionMode_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen convolution descriptor.
#[derive(Clone, Debug, PartialEq)]
pub struct ConvDesc {
    pub mode: u32,
    pub pads: Vec<i32>,
    pub strides: Vec<i32>,
    pub dilations: Vec<i32>,
    pub trans_pads: Vec<i32>,
    pub groups: i32,
    pub find_mode: i32,
    pub fp16_alt: i32,
    pub deterministic: i32,
    pub fp8_rounding: i32,
    /// The stochastic rounding seed of FP8 conversions (`FP8RoundingMode::seed`, random per descriptor).
    pub fp8_seed: u32,
    /// `miopenPaddingMode_t`: default (the pads as given), same or valid.
    pub padding_mode: u32,
}

impl Kind for ConvDesc {
    const TAG: u64 = 0x7a6c_6f63_6d63_6f6e;
    const HEAD: usize = size_of::<CxxConv>();
    fn head_init(head: *mut u8) {
        // SAFETY: `object` gives the head's memory.
        unsafe { CxxConv::write(head.cast(), &ConvDesc::default(), false) }
    }
    fn head_push(&self, head: *mut u8) {
        // SAFETY: a head `head_init` made.
        unsafe { CxxConv::write(head.cast(), self, true) }
    }
    fn head_drop(head: *mut u8) {
        // SAFETY: a head `head_init` made.
        unsafe { CxxConv::drop_at(head.cast()) }
    }
}

/// `MIOPEN_FIND_MODE` (`GetFindModeValue`, `find_controls.cpp:186-232`): a name, or a number from 1 to 7 as `stoul`
/// reads it, else MIOpen's default, dynamic hybrid (5).
fn default_find_mode() -> i32 {
    find_mode_value("MIOPEN_FIND_MODE", 5)
}

/// A find mode variable (`GetFindModeValueImpl2`): a name, or a number from 1 to 7, else `default`.
pub(crate) fn find_mode_value(name: &'static str, default: i32) -> i32 {
    let v = crate::env::string(name).unwrap_or_default().to_ascii_uppercase();
    match v.as_str() {
        "" => default,
        "NORMAL" => 1,
        "FAST" => 2,
        "HYBRID" => 3,
        "DYNAMIC_HYBRID" => 5,
        "TRUST_VERIFY" => 6,
        "TRUST_VERIFY_FULL" => 7,
        _ => match crate::env::strtoull(&v) {
            n @ 1..=7 => n as i32,
            _ => default,
        },
    }
}

/// A random seed, as `FP8RoundingMode::InitSeed` draws one from `std::random_device` (`convolution.hpp:93-99`).
fn random_seed() -> u32 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(std::time::SystemTime::now()) as u32
}

impl Default for ConvDesc {
    fn default() -> Self {
        Self {
            mode: miopenConvolution,
            pads: vec![0, 0],
            strides: vec![1, 1],
            dilations: vec![1, 1],
            trans_pads: vec![0, 0],
            groups: 1,
            find_mode: default_find_mode(),
            fp16_alt: -1,
            deterministic: 0,
            fp8_rounding: miopenF8RoundingMode_t::miopenF8RoundingModeStochastic as i32,
            fp8_seed: random_seed(),
            padding_mode: miopenPaddingMode_t::miopenPaddingDefault,
        }
    }
}

impl ConvDesc {
    /// MIOpen's constructor: checks the values; group and depthwise modes become plain convolution.
    pub fn new(mode: u32, pads: Vec<i32>, strides: Vec<i32>, dilations: Vec<i32>) -> R<Self> {
        let n = pads.len();
        check(
            strides.len() == n
                && dilations.len() == n
                && pads.iter().all(|&p| p >= 0)
                && strides.iter().all(|&s| s >= 1)
                && dilations.iter().all(|&d| d >= 1),
            "MIOpen expects padding >= 0, stride >= 1, dilation >= 1",
        )?;
        let mode = match mode {
            miopenConvolution | miopenGroupConv | miopenDepthwise => miopenConvolution,
            miopenTranspose => miopenTranspose,
            _ => return Err(BAD_PARM),
        };
        Ok(Self { mode, pads, strides, dilations, trans_pads: vec![0; n], ..Default::default() })
    }

    /// `ConvolutionAttribute::Deterministic` (`convolution.hpp:118-132`): `MIOPEN_DEBUG_CONVOLUTION_DETERMINISTIC`
    /// when set, else the attribute, is 1.
    pub fn is_deterministic(&self) -> bool {
        crate::env::bool_value("MIOPEN_DEBUG_CONVOLUTION_DETERMINISTIC").map_or(self.deterministic, i32::from) == 1
    }

    /// `ConvolutionAttribute::Gfx90aFp16alt` (`convolution.hpp:72-89`): `MIOPEN_DEBUG_CONVOLUTION_ATTRIB_FP16_ALT_IMPL`
    /// when set, else the attribute, is 1 for the forward direction, not 0 for the backward ones.
    pub fn fp16_alt_impl(&self, forward: bool) -> bool {
        let v = crate::env::num("MIOPEN_DEBUG_CONVOLUTION_ATTRIB_FP16_ALT_IMPL").map_or(self.fp16_alt, |v| v as i32);
        if forward { v == 1 } else { v != 0 }
    }

    pub fn spatial(&self) -> usize {
        self.pads.len()
    }

    pub fn transposed(&self) -> bool {
        self.mode == miopenTranspose
    }

    /// The output tensor of a forward convolution (transposed or not) of `x` by `w`, in `x`'s layout.
    pub fn output(&self, x: &TensorDesc, w: &TensorDesc) -> R<TensorDesc> {
        let sd = self.spatial();
        check(x.lens.len() == sd + 2 && w.lens.len() == sd + 2, "tensor dimensions do not match the convolution")?;
        check(x.dtype == w.dtype, "types do not match for the filter")?;
        let (n, c) = (x.lens[0], x.lens[1]);
        let (wk, wc) = (w.lens[0], w.lens[1]);
        let g = self.groups.max(1) as usize;
        let mut lens = vec![n, 0];
        if self.transposed() {
            check(c == wk && (g == 1 || wk % g == 0), "channels do not match for the filter")?;
            check(self.trans_pads.iter().zip(&self.strides).all(|(p, s)| p < s), "invalid output padding")?;
            lens[1] = wc * g;
            for i in 0..sd {
                let v = self.strides[i] as isize * (x.lens[2 + i] as isize - 1)
                    + 1
                    + self.dilations[i] as isize * (w.lens[2 + i] as isize - 1)
                    - 2 * self.pads[i] as isize
                    + self.trans_pads[i] as isize;
                lens.push(v.max(1) as usize);
            }
        } else {
            check(
                (g == 1 && c == wc) || (g > 1 && c % wc == 0 && wk % (c / wc) == 0),
                "channels do not match for the filter",
            )?;
            lens[1] = wk;
            for i in 0..sd {
                let v = (x.lens[2 + i] as isize - (1 + self.dilations[i] as isize * (w.lens[2 + i] as isize - 1))
                    + 2 * self.pads[i] as isize)
                    / self.strides[i] as isize
                    + 1;
                lens.push(v.max(1) as usize);
            }
        }
        // The output takes the input's layout: its dimensions in the order of the input's strides.
        let mut order: Vec<usize> = (0..lens.len()).collect();
        order.sort_by(|&a, &b| x.strides[b].cmp(&x.strides[a]).then(a.cmp(&b)));
        let mut strides = vec![0; lens.len()];
        let mut s = 1;
        for &d in order.iter().rev() {
            strides[d] = s;
            s *= lens[d];
        }
        let mut y = TensorDesc::make(x.dtype, None, lens, Some(strides))?;
        y.layout = x.layout;
        Ok(y)
    }
}

/// The convolution descriptor `d`.
pub fn conv<'a>(d: miopenConvolutionDescriptor_t) -> R<&'a ConvDesc> {
    object::get::<ConvDesc, _>(d)
}

fn conv_mut<'a>(d: miopenConvolutionDescriptor_t) -> R<object::Mut<'a, ConvDesc>> {
    object::update::<ConvDesc, _>(d)
}

/// Replaces `d` with `new` (groups, find mode and attributes back to their defaults, as MIOpen does).
fn reinit(d: miopenConvolutionDescriptor_t, new: R<ConvDesc>) -> Status {
    status((|| {
        let new = new?;
        *conv_mut(d)? = new;
        Ok(())
    })())
}

pub fn miopenCreateConvolutionDescriptor(d: Option<&mut miopenConvolutionDescriptor_t>) -> Status {
    status(object::create(d, ConvDesc::default()))
}

pub unsafe fn miopenDestroyConvolutionDescriptor(d: miopenConvolutionDescriptor_t) -> Status {
    status(object::destroy::<ConvDesc, _>(d))
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenInitConvolutionDescriptor(
    d: miopenConvolutionDescriptor_t,
    mode: miopenConvolutionMode_t::Type,
    pad_h: c_int,
    pad_w: c_int,
    stride_h: c_int,
    stride_w: c_int,
    dil_h: c_int,
    dil_w: c_int,
) -> Status {
    reinit(d, ConvDesc::new(mode, vec![pad_h, pad_w], vec![stride_h, stride_w], vec![dil_h, dil_w]))
}

pub unsafe fn miopenInitConvolutionNdDescriptor(
    d: miopenConvolutionDescriptor_t,
    spatial: c_int,
    pads: *const c_int,
    strides: *const c_int,
    dilations: *const c_int,
    mode: miopenConvolutionMode_t::Type,
) -> Status {
    let new = (|| {
        // SAFETY: each array has `spatial` values (the API's contract).
        let (p, s, dl) = unsafe {
            (
                crate::tensor::slice(pads, spatial)?,
                crate::tensor::slice(strides, spatial)?,
                crate::tensor::slice(dilations, spatial)?,
            )
        };
        ConvDesc::new(mode, p.to_vec(), s.to_vec(), dl.to_vec())
    })();
    reinit(d, new)
}

pub unsafe fn miopenGetConvolutionSpatialDim(d: miopenConvolutionDescriptor_t, spatial: Option<&mut c_int>) -> Status {
    status((|| {
        *deref(spatial)? = conv(d)?.spatial() as c_int;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetConvolutionDescriptor(
    d: miopenConvolutionDescriptor_t,
    mode: Option<&mut miopenConvolutionMode_t::Type>,
    pad_h: Option<&mut c_int>,
    pad_w: Option<&mut c_int>,
    stride_h: Option<&mut c_int>,
    stride_w: Option<&mut c_int>,
    dil_h: Option<&mut c_int>,
    dil_w: Option<&mut c_int>,
) -> Status {
    status((|| {
        let c = conv(d)?;
        if c.spatial() != 2 {
            return Err(miopenStatusUnknownError);
        }
        *deref(mode)? = c.mode;
        *deref(pad_h)? = c.pads[0];
        *deref(pad_w)? = c.pads[1];
        *deref(stride_h)? = c.strides[0];
        *deref(stride_w)? = c.strides[1];
        *deref(dil_h)? = c.dilations[0];
        *deref(dil_w)? = c.dilations[1];
        Ok(())
    })())
}

pub unsafe fn miopenGetConvolutionNdDescriptor(
    d: miopenConvolutionDescriptor_t,
    requested: c_int,
    spatial: *mut c_int,
    pads: *mut c_int,
    strides: *mut c_int,
    dilations: *mut c_int,
    mode: *mut miopenConvolutionMode_t::Type,
) -> Status {
    status((|| {
        let c = conv(d)?;
        if requested < 0 || c.spatial() < requested as usize {
            return Err(miopenStatusUnknownError);
        }
        let n = requested as usize;
        check(!pads.is_null() && !strides.is_null() && !dilations.is_null(), "null array")?;
        // SAFETY: the arrays have room for `requested` values and the other outputs are null or valid (the API's
        // contract).
        unsafe {
            if let Some(s) = spatial.as_mut() {
                *s = c.spatial() as c_int;
            }
            std::slice::from_raw_parts_mut(pads, n).copy_from_slice(&c.pads[..n]);
            std::slice::from_raw_parts_mut(strides, n).copy_from_slice(&c.strides[..n]);
            std::slice::from_raw_parts_mut(dilations, n).copy_from_slice(&c.dilations[..n]);
            if let Some(m) = mode.as_mut() {
                *m = c.mode;
            }
        }
        Ok(())
    })())
}

pub unsafe fn miopenGetConvolutionGroupCount(d: miopenConvolutionDescriptor_t, groups: Option<&mut c_int>) -> Status {
    status((|| {
        *deref(groups)? = conv(d)?.groups;
        Ok(())
    })())
}

pub unsafe fn miopenSetConvolutionGroupCount(d: miopenConvolutionDescriptor_t, groups: c_int) -> Status {
    status(conv_mut(d).map(|mut c| c.groups = groups))
}

pub unsafe fn miopenSetTransposeConvOutputPadding(
    d: miopenConvolutionDescriptor_t,
    adj_h: c_int,
    adj_w: c_int,
) -> Status {
    status((|| {
        let mut c = conv_mut(d)?;
        if c.spatial() != 2 {
            return Err(miopenStatusUnknownError);
        }
        c.trans_pads = vec![adj_h, adj_w];
        Ok(())
    })())
}

pub unsafe fn miopenSetTransposeConvNdOutputPadding(
    d: miopenConvolutionDescriptor_t,
    spatial: c_int,
    adj: *const c_int,
) -> Status {
    status((|| {
        let mut c = conv_mut(d)?;
        if spatial < 0 || spatial as usize != c.spatial() {
            return Err(miopenStatusUnknownError);
        }
        // SAFETY: `adj` has `spatial` values (the API's contract).
        c.trans_pads = unsafe { crate::tensor::slice(adj, spatial) }?.to_vec();
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetConvolutionForwardOutputDim(
    d: miopenConvolutionDescriptor_t,
    x: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    n: Option<&mut c_int>,
    c: Option<&mut c_int>,
    h: Option<&mut c_int>,
    wd: Option<&mut c_int>,
) -> Status {
    status((|| {
        let cd = conv(d)?;
        if cd.spatial() != 2 {
            return Err(miopenStatusUnknownError);
        }
        let y = cd.output(tensor(x)?, tensor(w)?)?;
        for (o, v) in [n, c, h, wd].into_iter().zip(&y.lens) {
            *deref(o)? = *v as c_int;
        }
        Ok(())
    })())
}

pub unsafe fn miopenGetConvolutionNdForwardOutputDim(
    d: miopenConvolutionDescriptor_t,
    x: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    ndim: Option<&mut c_int>,
    dims: *mut c_int,
) -> Status {
    status((|| {
        let y = conv(d)?.output(tensor(x)?, tensor(w)?)?;
        *deref(ndim)? = y.lens.len() as c_int;
        check(!dims.is_null(), "null array")?;
        // SAFETY: `dims` has room for the output's dimensions (the API's contract).
        let out = unsafe { std::slice::from_raw_parts_mut(dims, y.lens.len()) };
        for (o, &l) in out.iter_mut().zip(&y.lens) {
            *o = l as c_int;
        }
        Ok(())
    })())
}

pub unsafe fn miopenSetConvolutionFindMode(
    d: miopenConvolutionDescriptor_t,
    mode: miopenConvolutionFindMode_t::Type,
) -> Status {
    status((|| {
        // FindMode's values run from 1 to 7; 4 (the deprecated fast hybrid) is refused.
        check((1..8).contains(&mode) && mode != 4, "invalid find mode")?;
        conv_mut(d)?.find_mode = mode as i32;
        Ok(())
    })())
}

pub unsafe fn miopenGetConvolutionFindMode(
    d: miopenConvolutionDescriptor_t,
    mode: Option<&mut miopenConvolutionFindMode_t::Type>,
) -> Status {
    status((|| {
        *deref(mode)? = conv(d)?.find_mode as u32;
        Ok(())
    })())
}

pub unsafe fn miopenSetConvolutionAttribute(
    d: miopenConvolutionDescriptor_t,
    attr: miopenConvolutionAttrib_t::Type,
    value: c_int,
) -> Status {
    status((|| {
        let mut c = conv_mut(d)?;
        match attr {
            MIOPEN_CONVOLUTION_ATTRIB_FP16_ALT_IMPL => {
                check((-1..=1).contains(&value), "invalid FP16_ALT_IMPL")?;
                c.fp16_alt = value;
            }
            MIOPEN_CONVOLUTION_ATTRIB_DETERMINISTIC => {
                check((0..=1).contains(&value), "invalid DETERMINISTIC")?;
                c.deterministic = value;
            }
            MIOPEN_CONVOLUTION_ATTRIB_FP8_ROUNDING_MODE => {
                check((0..=1).contains(&value), "invalid FP8_ROUNDING_MODE")?;
                c.fp8_rounding = value;
            }
            _ => return Err(BAD_PARM),
        }
        Ok(())
    })())
}

pub unsafe fn miopenGetConvolutionAttribute(
    d: miopenConvolutionDescriptor_t,
    attr: miopenConvolutionAttrib_t::Type,
    value: Option<&mut c_int>,
) -> Status {
    status((|| {
        let c = conv(d)?;
        let v = match attr {
            MIOPEN_CONVOLUTION_ATTRIB_FP16_ALT_IMPL => c.fp16_alt,
            MIOPEN_CONVOLUTION_ATTRIB_DETERMINISTIC => c.deterministic,
            MIOPEN_CONVOLUTION_ATTRIB_FP8_ROUNDING_MODE => c.fp8_rounding,
            _ => return Err(BAD_PARM),
        };
        *deref(value)? = v;
        Ok(())
    })())
}

/// Exported without a declaration in MIOpen 3.5's header (for MIGraphX): sets the find mode without checking it.
/// # Safety
/// The pointer arguments are as MIOpen's API documents them: descriptors made by this library, outputs valid for
/// writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn miopenHiddenSetConvolutionFindMode(d: miopenConvolutionDescriptor_t, mode: c_int) -> Status {
    crate::entry::call("miopenHiddenSetConvolutionFindMode", || status(conv_mut(d).map(|mut c| c.find_mode = mode)))
}

/// Exported without a declaration in MIOpen 3.5's header (for MIGraphX): the find mode.
/// # Safety
/// The pointer arguments are as MIOpen's API documents them: descriptors made by this library, outputs valid for
/// writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn miopenHiddenGetConvolutionFindMode(
    d: miopenConvolutionDescriptor_t,
    mode: *mut c_int,
) -> Status {
    crate::entry::call("miopenHiddenGetConvolutionFindMode", || {
        status((|| {
            let c = conv(d)?;
            // SAFETY: null or a valid output (the API's contract).
            *deref(unsafe { mode.as_mut() })? = c.find_mode;
            Ok(())
        })())
    })
}

/// Exported without a declaration in MIOpen 3.5's header: the workspace MIOpen's composable-kernel backward-weights
/// solvers take for an alpha/beta case, by MIOpen's formula (4 or 8 bytes a filter element when the case scales or
/// blends, or half or bfloat16 channels per group are odd; else none).
/// # Safety
/// The pointer arguments are as MIOpen's API documents them: descriptors made by this library, outputs valid for
/// writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn miopenConvolutionABBackwardWeightsGetWorkSpaceSize(
    case: miopenAlphaBetaCase_t::Type,
    x: miopenTensorDescriptor_t,
    y: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    d: miopenConvolutionDescriptor_t,
    size: *mut usize,
) -> Status {
    use miopenAlphaBetaCase_t::*;
    use miopenDataType_t::*;
    crate::entry::call("miopenConvolutionABBackwardWeightsGetWorkSpaceSize", || {
        if crate::log::calls() {
            let pretty = "miopenStatus_t miopenConvolutionABBackwardWeightsGetWorkSpaceSize(const miopenAlphaBetaCase_t, \
                          const miopenTensorDescriptor_t, const miopenTensorDescriptor_t, \
                          const miopenTensorDescriptor_t, const miopenConvolutionDescriptor_t, size_t *)";
            let args: [(&str, &dyn crate::log::Arg); 4] = [
                ("alpha_beta_case", &case),
                ("inputTensorDesc", &x),
                ("outputTensorDesc", &y),
                ("weightsTensorDesc", &w),
            ];
            crate::log::call(pretty, &args);
        }
        status((|| {
            let (x, y, w, c) = (tensor(x)?, tensor(y)?, tensor(w)?, conv(d)?);
            check(x.lens.len() >= 2 && y.lens.len() >= 2, "tensors of fewer than 2 dimensions")?;
            let g = c.groups.max(1) as usize;
            let (k, ch) = (x.lens[1], y.lens[1]);
            let odd = |v: usize| !v.is_multiple_of(2);
            let needs = case == BILINEAR
                || case == SCALE
                || (matches!(y.dtype, miopenHalf | miopenBFloat16) && (odd(ch / g) || odd(k / g)));
            let bytes = match y.dtype {
                miopenDouble | miopenInt64 => 8,
                _ => 4,
            };
            // SAFETY: null or a valid output (the API's contract).
            *deref(unsafe { size.as_mut() })? = if needs { w.elements() * bytes } else { 0 };
            Ok(())
        })())
    })
}
