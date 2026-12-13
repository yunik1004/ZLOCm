//! MIOpen tensor descriptors: a data type, lengths and strides in elements, the layout they were set with, and the
//! cast type, as MIOpen's `TensorDescriptor` holds them (strides computed from the layout when not given; a
//! vectorized layout such as `NCHWc4` divides C by its vector length).

use crate::cxx::CxxTensor;
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::object::{self, Kind};
use std::ffi::c_int;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen tensor descriptor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TensorDesc {
    pub dtype: u32,
    pub lens: Vec<usize>,
    pub strides: Vec<usize>,
    pub layout: Option<u32>,
    /// Elements in each vector of a vectorized layout (`NCHWc4`: 4), else 1.
    pub vector: usize,
    pub cast: Option<u32>,
}

impl Kind for TensorDesc {
    const TAG: u64 = 0x7a6c_6f63_6d74_656e;
    const HEAD: usize = size_of::<CxxTensor>();
    fn head_init(head: *mut u8) {
        // SAFETY: `object` gives the head's memory, which stays where it is.
        unsafe { CxxTensor::init(head.cast()) }
    }
    fn head_push(&self, head: *mut u8) {
        // SAFETY: a head `head_init` made.
        unsafe { (*head.cast::<CxxTensor>()).set(self) }
    }
    fn head_drop(head: *mut u8) {
        // SAFETY: a head `head_init` made.
        unsafe { CxxTensor::drop_at(head.cast()) }
    }
    fn from_head(head: *const u8) -> Option<Self> {
        // SAFETY: a program's `TensorDescriptor` (the C API's contract: the handle is MIOpen's object).
        Some(unsafe { (*head.cast::<CxxTensor>()).desc() })
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

/// The bytes of one element of the MIOpen data type `t`.
pub fn type_size(t: u32) -> usize {
    match t {
        miopenHalf | miopenBFloat16 => 2,
        miopenInt8 | miopenFloat8_fnuz | miopenBFloat8_fnuz => 1,
        miopenDouble | miopenInt64 => 8,
        _ => 4,
    }
}

fn known_type(t: u32) -> bool {
    matches!(
        t,
        miopenHalf
            | miopenFloat
            | miopenInt32
            | miopenInt8
            | miopenBFloat16
            | miopenDouble
            | miopenFloat8_fnuz
            | miopenBFloat8_fnuz
            | miopenInt64
    )
}

/// Packed strides of `lens`, innermost last, scaled by `vector`.
pub fn packed_strides(lens: &[usize], vector: usize) -> Vec<usize> {
    let mut strides = vec![0; lens.len()];
    let mut s = vector;
    for i in (0..lens.len()).rev() {
        strides[i] = s;
        s *= lens[i];
    }
    strides
}

impl TensorDesc {
    /// A packed tensor of `lens` (MIOpen's default layout: NCHW for 4 dimensions, NCDHW for 5).
    pub fn packed(dtype: u32, lens: &[usize]) -> R<Self> {
        Self::make(dtype, default_layout(lens.len()), lens.to_vec(), None)
    }

    /// MIOpen's `TensorDescriptor` constructor: checks the arguments, computes strides from the layout when none are
    /// given.
    pub fn make(dtype: u32, layout: Option<u32>, mut lens: Vec<usize>, strides: Option<Vec<usize>>) -> R<Self> {
        check(known_type(dtype), "unsupported data type")?;
        check(!lens.is_empty(), "no dimensions")?;
        check(lens.iter().all(|&l| l > 0 && l <= i64::MAX as usize), "lengths must be > 0")?;
        if let Some(l) = layout {
            check(layout_dims(l) == Some(lens.len()), "unsupported layout")?;
        }
        let vector = match layout {
            Some(miopenTensorNCHWc4 | miopenTensorCHWNc4) => 4,
            Some(miopenTensorNCHWc8 | miopenTensorCHWNc8) => 8,
            _ => 1,
        };
        let strides = match strides {
            Some(s) => {
                check(s.len() == lens.len(), "lengths and strides differ in number")?;
                s
            }
            None => {
                if vector > 1 {
                    if matches!(layout, Some(miopenTensorCHWNc4 | miopenTensorCHWNc8)) {
                        lens = vec![lens[1], lens[2], lens[3], lens[0]];
                    }
                    let c = if matches!(layout, Some(miopenTensorCHWNc4 | miopenTensorCHWNc8)) { 0 } else { 1 };
                    check(lens[c].is_multiple_of(vector), "C is not a multiple of the vector length")?;
                    lens[c] /= vector;
                    packed_strides(&lens, vector)
                } else {
                    layout_strides(layout, &lens)
                }
            }
        };
        Ok(Self { dtype, lens, strides, layout, vector, cast: None })
    }

    /// Elements the tensor has (`GetElementSize`).
    pub fn elements(&self) -> usize {
        self.lens.iter().product::<usize>() * self.vector
    }

    /// Elements from the first to one past the last (`GetElementSpace`).
    pub fn space(&self) -> usize {
        self.lens.iter().zip(&self.strides).map(|(l, s)| (l - 1) * s).sum::<usize>() + self.vector
    }

    /// Bytes from the first element to past the last (`GetNumBytes`).
    pub fn bytes(&self) -> usize {
        type_size(self.dtype) * self.space()
    }

    /// Whether the elements fill the space they span, in any order (MIOpen's `IsPacked`,
    /// `projects/miopen/src/tensor.cpp:422`).
    pub fn is_packed(&self) -> bool {
        self.elements() == self.space()
    }

    /// MIOpen's `GetLayout` of 4 and 5 dimensions (`projects/miopen/src/tensor.cpp:615`): the dimension letters of
    /// NCHW or NCDHW ordered by stride, then length, descending, ties in their order; none for other ranks.
    fn stride_order(&self) -> Option<String> {
        let storage = match self.lens.len() {
            4 => "NCHW",
            5 => "NCDHW",
            _ => return None,
        };
        let mut order: Vec<usize> = (0..self.lens.len()).collect();
        order.sort_by(|&a, &b| (self.strides[b], self.lens[b]).cmp(&(self.strides[a], self.lens[a])));
        Some(order.iter().map(|&i| &storage[i..=i]).collect())
    }

    /// Whether MIOpen's `GetLayout_str` (`projects/miopen/src/tensor.cpp:604-620`) names NHWC or NDHWC: the layout
    /// the descriptor was made with, else the strides' order (`stride_order`).
    pub fn layout_is_nhwc(&self) -> bool {
        match self.layout {
            Some(l) => l == miopenTensorNHWC || l == miopenTensorNDHWC,
            None => matches!(self.stride_order().as_deref(), Some("NHWC" | "NDHWC")),
        }
    }

    /// MIOpen's `GetLayoutEnum` (`projects/miopen/src/tensor.cpp:543-584`): the layout the descriptor was made with,
    /// else, for 4 and 5 dimensions, the layout its strides order the dimensions in (`GetLayout`: by stride, then
    /// length, descending; ties keep their order), else the first of NCHW, NHWC, NCDHW, NDHWC and CHWN whose
    /// dimensions of length other than 1 have non-increasing strides (`IsPossibleLayout`); none for other ranks.
    pub fn layout_enum(&self) -> Option<u32> {
        if self.layout.is_some() {
            return self.layout;
        }
        let storage = match self.lens.len() {
            4 => "NCHW",
            5 => "NCDHW",
            _ => return None,
        };
        let name = self.stride_order()?;
        let known = [
            ("NCHW", miopenTensorNCHW),
            ("NHWC", miopenTensorNHWC),
            ("NCDHW", miopenTensorNCDHW),
            ("NDHWC", miopenTensorNDHWC),
            ("CHWN", miopenTensorCHWN),
        ];
        if let Some(&(_, l)) = known.iter().find(|(s, _)| *s == name) {
            return Some(l);
        }
        let possible = |layout: &str| {
            layout.len() == storage.len() && {
                let strides: Vec<usize> = layout
                    .chars()
                    .map(|c| storage.find(c).unwrap_or(0))
                    .filter(|&p| self.lens[p] != 1)
                    .map(|p| self.strides[p])
                    .collect();
                strides.windows(2).all(|w| w[0] >= w[1])
            }
        };
        known.iter().find(|(s, _)| possible(s)).map(|&(_, l)| l)
    }

    /// MIOpen's `GetFlattenedTensorDescriptor` (`projects/miopen/src/tensor.cpp:964-1005`): a packed tensor as one
    /// dimension, else its dimensions of length 1 dropped and each next one merged into the one before when that one
    /// spans it. A vectorized tensor stays as it is.
    pub fn flattened(&self) -> R<Self> {
        if self.vector != 1 {
            return Ok(self.clone());
        }
        if self.is_packed() {
            return Self::make(self.dtype, None, vec![self.elements()], Some(vec![1]));
        }
        let mut dims = self.lens.iter().zip(&self.strides).filter(|(l, _)| **l != 1).map(|(&l, &s)| (l, s));
        let Some((mut flat_len, mut prev_stride)) = dims.next() else { return Ok(self.clone()) };
        let (mut lens, mut strides) = (vec![], vec![]);
        for (len, stride) in dims {
            if stride != 0 && len == prev_stride / stride {
                flat_len *= len;
            } else {
                lens.push(flat_len);
                strides.push(prev_stride);
                flat_len = len;
            }
            prev_stride = stride;
        }
        lens.push(flat_len);
        strides.push(prev_stride);
        Self::make(self.dtype, None, lens, Some(strides))
    }

    /// MIOpen's `GetConsistentFlattenedTensorDescriptors` (`projects/miopen/src/include/miopen/tensor_ops.hpp`):
    /// tensors of the lengths of `ts[0]`, all packed with the same strides (or of no length other than 1), as one
    /// dimension each; otherwise with the dimensions of length 1 dropped and each next dimension merged into the
    /// one before when it spans it in every tensor. The lengths stay alike; each tensor keeps its own strides.
    pub fn consistent_flattened(ts: &[&Self]) -> R<Vec<Self>> {
        let lens = &ts[0].lens;
        let dims: Vec<usize> = (0..lens.len()).filter(|&d| lens[d] != 1).collect();
        let packed = ts.iter().all(|t| t.is_packed()) && ts.iter().all(|t| t.strides == ts[0].strides);
        if packed || dims.is_empty() {
            let n = ts[0].elements();
            return ts.iter().map(|t| Self::make(t.dtype, None, vec![n], Some(vec![1]))).collect();
        }
        let (mut flat_lens, mut flat_strides) = (vec![], vec![vec![]; ts.len()]);
        let mut flat_len = lens[dims[0]];
        for w in dims.windows(2) {
            let (prev, d) = (w[0], w[1]);
            let full = ts.iter().all(|t| t.strides[d] != 0 && lens[d] == t.strides[prev] / t.strides[d]);
            if full {
                flat_len *= lens[d];
            } else {
                flat_lens.push(flat_len);
                for (s, t) in flat_strides.iter_mut().zip(ts) {
                    s.push(t.strides[prev]);
                }
                flat_len = lens[d];
            }
        }
        let last = dims[dims.len() - 1];
        flat_lens.push(flat_len);
        for (s, t) in flat_strides.iter_mut().zip(ts) {
            s.push(t.strides[last]);
        }
        ts.iter().zip(flat_strides).map(|(t, s)| Self::make(t.dtype, None, flat_lens.clone(), Some(s))).collect()
    }

    /// Whether the strides are the packed ones of the lengths, innermost last.
    pub fn is_contiguous(&self) -> bool {
        self.vector == 1
            && self
                .lens
                .iter()
                .zip(&self.strides)
                .zip(packed_strides(&self.lens, 1))
                .all(|((&l, &s), p)| l == 1 || s == p)
    }

    /// Lengths and strides with trailing dimensions of length 1 added up to `min_dims`.
    pub fn padded(&self, min_dims: usize) -> (Vec<usize>, Vec<usize>) {
        let (mut lens, mut strides) = (self.lens.clone(), self.strides.clone());
        if self.vector > 1 {
            lens.push(self.vector);
            strides.push(1);
        }
        while lens.len() < min_dims {
            lens.push(1);
            strides.push(1);
        }
        (lens, strides)
    }

    /// The bytes of one element.
    pub fn type_size(&self) -> usize {
        type_size(self.dtype)
    }
}

fn default_layout(dims: usize) -> Option<u32> {
    match dims {
        4 => Some(miopenTensorNCHW),
        5 => Some(miopenTensorNCDHW),
        _ => None,
    }
}

fn layout_dims(layout: u32) -> Option<usize> {
    match layout {
        miopenTensorNCHW | miopenTensorNHWC | miopenTensorCHWN | miopenTensorNCHWc4 | miopenTensorNCHWc8
        | miopenTensorCHWNc4 | miopenTensorCHWNc8 => Some(4),
        miopenTensorNCDHW | miopenTensorNDHWC => Some(5),
        _ => None,
    }
}

/// The strides of `lens` (in N, C, spatial order) stored in `layout`'s order.
fn layout_strides(layout: Option<u32>, lens: &[usize]) -> Vec<usize> {
    // The storage order as indices of the logical dimensions, outermost first.
    let order: &[usize] = match layout {
        Some(miopenTensorNHWC) => &[0, 2, 3, 1],
        Some(miopenTensorCHWN) => &[1, 2, 3, 0],
        Some(miopenTensorNDHWC) => &[0, 2, 3, 4, 1],
        _ => return packed_strides(lens, 1),
    };
    let mut strides = vec![0; lens.len()];
    let mut s = 1;
    for &d in order.iter().rev() {
        strides[d] = s;
        s *= lens[d];
    }
    strides
}

/// The tensor descriptor `d`.
pub fn tensor<'a>(d: miopenTensorDescriptor_t) -> R<&'a TensorDesc> {
    object::get::<TensorDesc, _>(d)
}

/// The tensor descriptor `d`, to change.
pub fn tensor_mut<'a>(d: miopenTensorDescriptor_t) -> R<object::Mut<'a, TensorDesc>> {
    object::update::<TensorDesc, _>(d)
}

/// `n` values from the C array `p`; `miopenStatusBadParm` for a null array or a negative count.
///
/// # Safety
/// `p` is null or points at `n` values.
pub unsafe fn slice<'a, T>(p: *const T, n: c_int) -> R<&'a [T]> {
    check(!p.is_null() && n >= 0, "null array")?;
    // SAFETY: the caller's.
    Ok(unsafe { std::slice::from_raw_parts(p, n as usize) })
}

/// `v` as lengths: each must be positive.
fn lengths<T: Copy + TryInto<usize>>(v: &[T]) -> R<Vec<usize>> {
    v.iter().map(|&x| x.try_into().map_err(|_| BAD_PARM)).collect()
}

fn set(d: miopenTensorDescriptor_t, t: R<TensorDesc>) -> Status {
    status((|| {
        let t = t?;
        *tensor_mut(d)? = t;
        Ok(())
    })())
}

pub fn miopenCreateTensorDescriptor(d: Option<&mut miopenTensorDescriptor_t>) -> Status {
    status(object::create(d, TensorDesc { dtype: miopenFloat, vector: 1, ..Default::default() }))
}

pub unsafe fn miopenDestroyTensorDescriptor(d: miopenTensorDescriptor_t) -> Status {
    status(object::destroy::<TensorDesc, _>(d))
}

pub unsafe fn miopenSet4dTensorDescriptor(
    d: miopenTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
    n: c_int,
    c: c_int,
    h: c_int,
    w: c_int,
) -> Status {
    set(d, lengths(&[n, c, h, w]).and_then(|l| TensorDesc::make(dtype, Some(miopenTensorNCHW), l, None)))
}

pub unsafe fn miopenSetNdTensorDescriptorWithLayout(
    d: miopenTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
    layout: miopenTensorLayout_t::Type,
    lens: *const c_int,
    num_lens: c_int,
) -> Status {
    // SAFETY: `lens` has `num_lens` values (the API's contract).
    let lens = unsafe { slice(lens, num_lens) }.and_then(lengths);
    set(d, lens.and_then(|l| TensorDesc::make(dtype, Some(layout), l, None)))
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSet4dTensorDescriptorEx(
    d: miopenTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
    n: c_int,
    c: c_int,
    h: c_int,
    w: c_int,
    ns: c_int,
    cs: c_int,
    hs: c_int,
    ws: c_int,
) -> Status {
    let t = lengths(&[n, c, h, w]).and_then(|l| {
        let s = lengths(&[ns, cs, hs, ws])?;
        TensorDesc::make(dtype, None, l, Some(s))
    });
    set(d, t)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGet4dTensorDescriptor(
    d: miopenTensorDescriptor_t,
    dtype: Option<&mut miopenDataType_t::Type>,
    n: Option<&mut c_int>,
    c: Option<&mut c_int>,
    h: Option<&mut c_int>,
    w: Option<&mut c_int>,
    ns: Option<&mut c_int>,
    cs: Option<&mut c_int>,
    hs: Option<&mut c_int>,
    ws: Option<&mut c_int>,
) -> Status {
    status((|| {
        let t = tensor(d)?;
        check(t.lens.len() >= 4, "not a 4-dimensional tensor")?;
        *deref(dtype)? = t.dtype;
        for (o, v) in [n, c, h, w].into_iter().zip(&t.lens) {
            *deref(o)? = *v as c_int;
        }
        for (o, v) in [ns, cs, hs, ws].into_iter().zip(&t.strides) {
            *deref(o)? = *v as c_int;
        }
        Ok(())
    })())
}

pub unsafe fn miopenSetTensorDescriptor(
    d: miopenTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
    nb_dims: c_int,
    dims: *const c_int,
    strides: *const c_int,
) -> Status {
    let t = (|| {
        // SAFETY: `dims` and a non-null `strides` have `nb_dims` values (the API's contract).
        let lens = lengths(unsafe { slice(dims, nb_dims) }?)?;
        let strides = if strides.is_null() { None } else { Some(lengths(unsafe { slice(strides, nb_dims) }?)?) };
        let layout = if strides.is_none() { default_layout(lens.len()) } else { None };
        TensorDesc::make(dtype, layout, lens, strides)
    })();
    set(d, t)
}

pub unsafe fn miopenSetTensorDescriptorV2(
    d: miopenTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
    nb_dims: c_int,
    dims: *const usize,
    strides: *const usize,
) -> Status {
    let t = (|| {
        // SAFETY: as `miopenSetTensorDescriptor`.
        let lens = unsafe { slice(dims, nb_dims) }?.to_vec();
        let strides = if strides.is_null() { None } else { Some(unsafe { slice(strides, nb_dims) }?.to_vec()) };
        let layout = if strides.is_none() { default_layout(lens.len()) } else { None };
        TensorDesc::make(dtype, layout, lens, strides)
    })();
    set(d, t)
}

pub unsafe fn miopenSetTensorCastType(d: miopenTensorDescriptor_t, cast: miopenDataType_t::Type) -> Status {
    status(tensor_mut(d).map(|mut t| t.cast = Some(cast)))
}

/// Not declared by MIOpen 3.5's header; its C++ signature takes the output by reference: the cast type, or the data
/// type when none is set.
/// # Safety
/// The pointer arguments are as MIOpen's API documents them: descriptors made by this library, outputs valid for
/// writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn miopenGetTensorCastType(
    d: miopenTensorDescriptor_t,
    cast: *mut miopenDataType_t::Type,
) -> Status {
    crate::entry::call("miopenGetTensorCastType", || {
        if crate::log::calls() {
            let pretty = "miopenStatus_t miopenGetTensorCastType(miopenTensorDescriptor_t, miopenDataType_t &)";
            crate::log::call(pretty, &[("tensorDesc", &d)]);
        }
        status((|| {
            let t = tensor(d)?;
            // SAFETY: a reference to the output, as a pointer.
            let cast = deref(unsafe { cast.as_mut() })?;
            *cast = t.cast.unwrap_or(t.dtype);
            Ok(())
        })())
    })
}

pub unsafe fn miopenGetTensorDescriptorSize(d: miopenTensorDescriptor_t, size: Option<&mut c_int>) -> Status {
    status((|| {
        *deref(size)? = tensor(d)?.lens.len() as c_int;
        Ok(())
    })())
}

pub unsafe fn miopenGetTensorDescriptor(
    d: miopenTensorDescriptor_t,
    dtype: *mut miopenDataType_t::Type,
    dims: *mut c_int,
    strides: *mut c_int,
) -> Status {
    status((|| {
        let t = tensor(d)?;
        // SAFETY: each non-null output has room for the tensor's dimensions (the API's contract).
        unsafe {
            if let Some(dt) = dtype.as_mut() {
                *dt = t.dtype;
            }
            for (i, (&l, &s)) in t.lens.iter().zip(&t.strides).enumerate() {
                if !dims.is_null() {
                    *dims.add(i) = l as c_int;
                }
                if !strides.is_null() {
                    *strides.add(i) = s as c_int;
                }
            }
        }
        Ok(())
    })())
}

pub unsafe fn miopenGetTensorNumBytes(d: miopenTensorDescriptor_t, bytes: Option<&mut usize>) -> Status {
    status((|| {
        *deref(bytes)? = tensor(d)?.bytes();
        Ok(())
    })())
}
