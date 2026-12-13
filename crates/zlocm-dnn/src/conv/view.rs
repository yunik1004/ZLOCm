//! A convolution problem as MIOpen's `conv::ProblemDescription` reads it (`src/include/miopen/conv/problem_description.hpp`),
//! in cuDNN's roles: x is the forward input, w the filter, y the forward output, whatever the direction.

use super::algo::{Dir, Problem};
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;

/// The layout MIOpen names a tensor by (`GetLayout_str`): NCHW or NCDHW (MIOpen's default), NHWC or NDHWC, other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Default,
    ChannelsLast,
    Other,
}

/// The problem's figures, lengths of absent spatial dimensions 1 (depth first: `[d, h, w]`).
#[derive(Clone, Debug)]
pub struct View {
    pub dir: Dir,
    /// The spatial dimensions: 2 (1-dimensional problems run as 2-dimensional) or 3.
    pub spatial: usize,
    /// The data types of x, w and y.
    pub tx: u32,
    pub tw: u32,
    pub ty: u32,
    pub n: usize,
    pub c: usize,
    pub k: usize,
    pub groups: usize,
    pub i: [usize; 3],
    pub o: [usize; 3],
    pub f: [usize; 3],
    pub pad: [usize; 3],
    pub stride: [usize; 3],
    pub dil: [usize; 3],
    /// The layouts of x, w and y.
    pub lx: Layout,
    pub lw: Layout,
    pub ly: Layout,
    /// Whether every tensor is packed.
    pub packed: bool,
    /// Whether a tensor has a cast type.
    pub cast: bool,
}

fn layout(t: &TensorDesc) -> Layout {
    match t.layout_enum() {
        Some(l) if l == miopenTensorNCHW || l == miopenTensorNCDHW => Layout::Default,
        Some(l) if l == miopenTensorNHWC || l == miopenTensorNDHWC => Layout::ChannelsLast,
        // MIOpen's 3-dimensional tensors of other than 4 or 5 dimensions are 1-dimensional problems' (NCW).
        None if t.lens.len() == 3 => Layout::Default,
        _ => Layout::Other,
    }
}

/// Spatial figures right-aligned in `[d, h, w]`, absent ones `fill`.
fn spatial3<T: Copy>(v: &[T], fill: T) -> [T; 3] {
    let mut out = [fill; 3];
    let k = v.len().min(3);
    out[3 - k..].copy_from_slice(&v[v.len() - k..]);
    out
}

impl View {
    pub fn of(p: &Problem) -> View {
        let sd = p.conv.spatial();
        let lens3 = |t: &TensorDesc| spatial3(t.lens.get(2..).unwrap_or(&[]), 1);
        let i32s = |v: &[i32], fill: usize| spatial3(&v.iter().map(|&x| x.max(0) as usize).collect::<Vec<_>>(), fill);
        View {
            dir: p.dir,
            spatial: sd.max(2),
            tx: p.x.dtype,
            tw: p.w.dtype,
            ty: p.y.dtype,
            n: p.x.lens[0],
            c: p.x.lens[1],
            k: p.y.lens[1],
            groups: p.conv.groups.max(1) as usize,
            i: lens3(&p.x),
            o: lens3(&p.y),
            f: lens3(&p.w),
            pad: i32s(&p.conv.pads, 0),
            stride: i32s(&p.conv.strides, 1),
            dil: i32s(&p.conv.dilations, 1),
            lx: layout(&p.x),
            lw: layout(&p.w),
            ly: layout(&p.y),
            packed: [&p.x, &p.w, &p.y].iter().all(|t| t.is_packed()),
            cast: [&p.x, &p.w, &p.y].iter().any(|t| t.cast.is_some()),
        }
    }

    /// `IsFp32` and the like: every tensor of type `t`.
    pub fn all(&self, t: u32) -> bool {
        self.tx == t && self.tw == t && self.ty == t
    }

    pub fn fp32(&self) -> bool {
        self.all(miopenFloat)
    }

    /// `IsLayoutDefault`: every tensor NCHW / NCDHW.
    pub fn nchw(&self) -> bool {
        self.lx == Layout::Default && self.lw == Layout::Default && self.ly == Layout::Default
    }

    /// `IsLayoutNHWC`: every tensor NHWC / NDHWC.
    pub fn nhwc(&self) -> bool {
        self.lx == Layout::ChannelsLast && self.lw == Layout::ChannelsLast && self.ly == Layout::ChannelsLast
    }

    pub fn is2d(&self) -> bool {
        self.spatial == 2
    }

    /// The element size of the data type (`GetInElementSize` and the like).
    pub fn esize(&self) -> usize {
        crate::tensor::type_size(self.tx)
    }

    /// `C / groups` and `K / groups`.
    pub fn cg(&self) -> usize {
        self.c / self.groups
    }

    pub fn kg(&self) -> usize {
        self.k / self.groups
    }

    /// Spatial products of input, output and filter.
    pub fn in_sp(&self) -> usize {
        self.i.iter().product()
    }

    pub fn out_sp(&self) -> usize {
        self.o.iter().product()
    }

    pub fn f_sp(&self) -> usize {
        self.f.iter().product()
    }
}
