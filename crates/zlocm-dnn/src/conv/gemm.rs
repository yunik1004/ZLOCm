//! MIOpen's GEMM convolution solvers' invokers (`solver/conv/gemm.cpp`, `gemm_bwd.cpp`, `gemm_wrw.cpp`): the GEMMs
//! on rocBLAS with the descriptors `gemm_v2.cpp`'s `CreateGemm*Descriptor*` make (`rocblas.rs`; int8 in, int32
//! compute and output), im2col, the transposes, int8's `transpose_packed_MN2NM`, col2im and the int32 output's
//! `CastTensor` as zlocm's copies of MIOpen's kernels (`kernels/conv_gemm.cu`), in the invokers' order.

use super::algo::{Buffers, Dir, Problem};
use super::view::View;
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::{self, linear};
use crate::rocblas::{self, Backend, Call, GemmDescriptor};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::Kernels;

pub(crate) static GEMM: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/conv_gemm.fatbin")));

/// `struct GemmParams` of `kernels/conv_gemm.cu`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GemmParams {
    pub n: i64,
    pub c: i64,
    pub k: i64,
    pub groups: i64,
    pub i: [i64; 3],
    pub o: [i64; 3],
    pub f: [i64; 3],
    pub pad: [i32; 3],
    pub stride: [i32; 3],
    pub dil: [i32; 3],
}

impl GemmParams {
    pub fn of(v: &View) -> GemmParams {
        let l = |a: [usize; 3]| a.map(|x| x as i64);
        let s = |a: [usize; 3]| a.map(|x| x as i32);
        GemmParams {
            n: v.n as i64,
            c: v.c as i64,
            k: v.k as i64,
            groups: v.groups as i64,
            i: l(v.i),
            o: l(v.o),
            f: l(v.f),
            pad: s(v.pad),
            stride: s(v.stride),
            dil: s(v.dil),
        }
    }
}

/// `struct Transpose` of `kernels/conv_gemm.cu`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Transpose {
    in_off: i64,
    out_off: i64,
    n: i32,
    c: i32,
    h_n: i32,
    w_n: i32,
    h_c: i32,
    w_c: i32,
    h_stride: i32,
    w_stride: i32,
}

/// The shape of a GEMM descriptor: transposes, `m n k`, leading dimensions, batch count, strides and beta (alpha is
/// 1 in every convolution descriptor).
struct Shape {
    trans: (bool, bool),
    mnk: (usize, usize, usize),
    ld: (usize, usize, usize),
    batch: usize,
    strides: (usize, usize, usize),
    beta: f32,
}

/// A solver's call: the problem's figures, element type, descriptor attributes and kernel suffix.
struct Ctx<'a> {
    h: &'a Handle,
    v: View,
    t: &'static str,
    /// The kernel suffix of the output's copies: the input's, or 32-bit integers for int8 problems (whose float or
    /// int32 output the GEMM writes as int32 and MIOpen copies as the output type, the same bits).
    ty: &'static str,
    dtype: u32,
    deterministic: bool,
    alt: bool,
}

impl Ctx<'_> {
    /// The descriptor of `s` with the problem's data type, the convolution's deterministic attribute and the
    /// direction's FP16 alternate implementation (`tmp.deterministic`, `tmp.gfx90a_alt_impl` in the invokers).
    fn desc(&self, s: Shape) -> GemmDescriptor {
        let mut g = GemmDescriptor::new(
            false,
            s.trans,
            s.mnk,
            s.ld,
            s.batch,
            s.strides,
            (1.0, s.beta),
            self.dtype,
            self.deterministic,
        );
        g.gfx90a_alt_impl = self.alt;
        g
    }

    /// The invokers' GEMM call: a status `CallGemm*` returns (no backend) is their "GEMM execution failure"
    /// exception, `miopenStatusUnknownError`; one it throws is its own.
    fn gemm(&self, g: GemmDescriptor, a: (u64, usize), b: (u64, usize), c: (u64, usize), call: Call) -> R {
        rocblas::gemm(self.h, g, a, b, c, Backend::Rocblas, call).map_err(|e| match e.status {
            miopenStatusNotImplemented => miopenStatusUnknownError,
            s => s,
        })
    }

    /// Im2ColGPU of image `n` of `x` into `col`.
    fn im2col(&self, x: u64, col: u64, n: usize) -> R {
        let v = &self.v;
        let shape = linear((v.c * v.f_sp() * v.out_sp()) as u64);
        let args = zlocm_kernels::args![x, col, GemmParams::of(v), n as i64];
        // SAFETY: image n of the packed input and a workspace of C * filter * output pixels elements.
        unsafe { kernels::launch(&GEMM, self.h, &format!("im2col{}", self.t), shape, &args) }
    }

    /// `transpose_NCHW2CNHW` (`to_cnhw`, of the input's type) or `transpose_CNHW2NCHW` (of the output's).
    fn transpose(&self, to_cnhw: bool, src: u64, dst: u64, t: Transpose) -> R {
        let shape = linear(t.c as u64 * t.n as u64 * t.h_c as u64 * t.w_c as u64);
        let (name, sfx) = if to_cnhw { ("nchw2cnhw", self.t) } else { ("cnhw2nchw", self.ty) };
        // SAFETY: the transposes' sides lie in the problem's packed tensors and the solver's workspace.
        unsafe { kernels::launch(&GEMM, self.h, &format!("{name}{sfx}"), shape, &zlocm_kernels::args![src, dst, t]) }
    }

    /// `transpose_packed_MN2NM` of int8 `[m][n]` at element `in_off` of `src` into `[n][m]` at `out_off` of `dst`.
    fn mn2nm(&self, (src, in_off): (u64, usize), (dst, out_off): (u64, usize), m: usize, n: usize) -> R {
        let args = zlocm_kernels::args![src, dst, n as i32, m as i32, in_off as i64, out_off as i64];
        // SAFETY: `m n` bytes at both sides, in the problem's packed input and the solver's workspace.
        unsafe { kernels::launch(&GEMM, self.h, "mn2nm_i8", linear((m * n) as u64), &args) }
    }

    /// The int8 invokers' last step: `CastTensor` of the GEMMs' int32 output in place into the output's type with
    /// alpha `lowp_quant` (1: MIOpen's API never sets another) and clamping. Into int32 it is MIOpen's copy of the
    /// buffer onto itself, which changes nothing.
    fn cast_out(&self, y: u64) -> R {
        if self.v.ty == miopenInt32 {
            return Ok(());
        }
        let n = (self.v.n * self.v.k * self.v.out_sp()) as i64;
        let args = zlocm_kernels::args![y, y, 1.0f32, 1i32, n];
        // SAFETY: the packed output's n 32-bit elements.
        unsafe { kernels::launch(&GEMM, self.h, "cast_i32_f32", linear(n as u64), &args) }
    }

    /// Col2ImGPU of `col` into image `n` of `dx`.
    fn col2im(&self, col: u64, dx: u64, n: usize) -> R {
        let v = &self.v;
        let shape = linear((v.c * v.in_sp()) as u64);
        let args = zlocm_kernels::args![col, dx, GemmParams::of(v), n as i64];
        // SAFETY: the workspace GemmBwdRest's GEMM wrote and image n of the packed dx.
        unsafe { kernels::launch(&GEMM, self.h, &format!("col2im{}", self.t), shape, &args) }
    }
}

/// The 2-dimensional transpose of `n` images of `c` channels between `[h_n, w_n]` (sampled at the strides) and
/// `[h_c, w_c]`.
fn tr(
    n: usize,
    c: usize,
    nchw: (usize, usize),
    cnhw: (usize, usize),
    off: (usize, usize),
    stride: (usize, usize),
) -> Transpose {
    let i = |x: usize| x as i32;
    Transpose {
        in_off: off.0 as i64,
        out_off: off.1 as i64,
        n: i(n),
        c: i(c),
        h_n: i(nchw.0),
        w_n: i(nchw.1),
        h_c: i(cnhw.0),
        w_c: i(cnhw.1),
        h_stride: i(stride.0),
        w_stride: i(stride.1),
    }
}

/// Runs the GEMM solver of registry id `id` (88-102) on `p` as MIOpen's invoker does (int8 forward into float or
/// int32 by 89-91); UnknownError when the
/// workspace is short of what the solver takes (the invokers' exception), the GEMM's status when rocBLAS fails.
pub fn run(h: &Handle, id: u64, p: &Problem, b: Buffers) -> R {
    let v = View::of(p);
    let int8 = p.x.dtype == miopenInt8;
    let t = if int8 { "_i8" } else { kernels::suffix(p.x.dtype)? };
    let ctx = Ctx {
        h,
        t,
        ty: if int8 { "_i32" } else { t },
        dtype: p.x.dtype,
        deterministic: p.conv.is_deterministic(),
        alt: p.conv.fp16_alt_impl(p.dir == Dir::Fwd),
        v: v.clone(),
    };
    let ws_req = super::gfx950::gemm_workspace(id, &v);
    let short = (b.ws == 0 && ws_req > 0) || b.ws_size < ws_req;
    let (n, c, k, g) = (v.n, v.c, v.k, v.groups);
    let (isp, osp, fsp) = (v.in_sp(), v.out_sp(), v.f_sp());
    let (ih, iw, oh, ow) = (v.i[1], v.i[2], v.o[1], v.o[2]);
    let (sh, sw) = (v.stride[1], v.stride[2]);
    let es = v.esize();
    let grouped = g > 1;
    // The strided-batched descriptor of one GEMM per group (`CreateGemmDescriptorGroupConv*`), else `single`.
    let per_group =
        |s: Shape| if grouped { (Shape { batch: g, ..s }, Call::StridedBatched) } else { (s, Call::Single) };
    match (p.dir, id) {
        // GemmFwd1x1_0_1 (`gemm.cpp:661-818`).
        (Dir::Fwd, 88) if grouped => {
            let (m, nn, kk) = (k / g, osp, c / g);
            let s = Shape {
                trans: (false, false),
                mnk: (m, nn, kk),
                ld: (kk, nn, nn),
                batch: g,
                strides: (m * kk, kk * nn, m * nn),
                beta: 0.0,
            };
            let d = ctx.desc(s);
            for i in 0..n {
                ctx.gemm(d, (b.w, 0), (b.x, i * c * isp), (b.y, i * k * osp), Call::StridedBatched)?;
            }
            Ok(())
        }
        (Dir::Fwd, 88) => {
            let s = Shape {
                trans: (false, false),
                mnk: (k, isp, c),
                ld: (c, isp, isp),
                batch: n,
                strides: (0, c * isp, k * isp),
                beta: 0.0,
            };
            ctx.gemm(ctx.desc(s), (b.w, 0), (b.x, 0), (b.y, 0), Call::StridedBatched)
        }
        // GemmFwd1x1_0_1_int8 (`gemm.cpp:515-631`): per image, the input transposed to [pixels][C] into the
        // workspace, then y = w * that (B transposed), into int32; then the cast.
        (Dir::Fwd, 89) => {
            if short {
                return Err(miopenStatusUnknownError);
            }
            let s = Shape {
                trans: (false, true),
                mnk: (k, osp, c),
                ld: (c, c, osp),
                batch: 1,
                strides: (0, 0, 0),
                beta: 0.0,
            };
            let d = ctx.desc(s);
            for i in 0..n {
                ctx.mn2nm((b.x, i * c * isp), (b.ws, 0), c, isp)?;
                ctx.gemm(d, (b.w, 0), (b.ws, 0), (b.y, i * k * osp), Call::Single)?;
            }
            ctx.cast_out(b.y)
        }
        // GemmFwd1x1_0_2 (`gemm.cpp:249-447`): y = CNHW2NCHW(w * NCHW2CNHW(x)). int8: the CNHW input transposed
        // again to [N pixels][C] after it (B transposed in the ungrouped GEMM, the grouped one reading the CNHW
        // copy), its size then doubled and divided by the output's size over the input's (int32 elements), the
        // GEMM's output there; then the cast. MIOpen divides rounding down, so with N C pixels odd the output's
        // first element shares two bytes with the transposed input's end, which the GEMM still reads; zlocm rounds
        // up (a deliberate deviation; the workspace grows by those 2 bytes).
        (Dir::Fwd, 90) => {
            if short {
                return Err(miopenStatusUnknownError);
            }
            ctx.transpose(true, b.x, b.ws, tr(n, c, (ih, iw), (oh, ow), (0, 0), (sh, sw)))?;
            let mut x_t = n * c * osp;
            let mut b_off = 0;
            if int8 {
                b_off = x_t;
                ctx.mn2nm((b.ws, 0), (b.ws, x_t), c, n * osp)?;
                x_t = (2 * x_t).div_ceil(crate::tensor::type_size(v.ty) / es);
            }
            let (m, nn, kk) = (k / g, n * osp, c / g);
            let trans_b = int8 && !grouped;
            let (s, call) = per_group(Shape {
                trans: (false, trans_b),
                mnk: (m, nn, kk),
                ld: (kk, if trans_b { kk } else { nn }, nn),
                batch: 1,
                strides: if grouped { (m * kk, kk * nn, m * nn) } else { (0, 0, 0) },
                beta: 0.0,
            });
            let b_off = if grouped { 0 } else { b_off };
            ctx.gemm(ctx.desc(s), (b.w, 0), (b.ws, b_off), (b.ws, x_t), call)?;
            ctx.transpose(false, b.ws, b.y, tr(n, k, (oh, ow), (oh, ow), (x_t, 0), (1, 1)))?;
            if int8 { ctx.cast_out(b.y) } else { Ok(()) }
        }
        // GemmFwdRest (`gemm.cpp:884-1063`): per image, y = w * Im2Col(x). int8: the columns transposed to
        // [pixels][C filter] after them (B transposed in the ungrouped GEMM, the grouped one reading the columns),
        // into int32; then the cast.
        (Dir::Fwd, 91) => {
            if short {
                return Err(miopenStatusUnknownError);
            }
            let (m, nn, kk) = (k / g, osp, c / g * fsp);
            let trans_b = int8 && !grouped;
            let (s, call) = per_group(Shape {
                trans: (false, trans_b),
                mnk: (m, nn, kk),
                ld: (kk, if trans_b { kk } else { nn }, nn),
                batch: 1,
                strides: if grouped { (m * kk, kk * nn, m * nn) } else { (0, 0, 0) },
                beta: 0.0,
            });
            let d = ctx.desc(s);
            for i in 0..n {
                ctx.im2col(b.x, b.ws, i)?;
                let mut b_off = 0;
                if int8 {
                    b_off = c * fsp * osp;
                    ctx.mn2nm((b.ws, 0), (b.ws, b_off), c * fsp, osp)?;
                }
                let b_off = if grouped { 0 } else { b_off };
                ctx.gemm(d, (b.w, 0), (b.ws, b_off), (b.y, i * k * osp), call)?;
            }
            if int8 { ctx.cast_out(b.y) } else { Ok(()) }
        }
        // GemmBwd1x1_stride2 (`gemm_bwd.cpp:206-342`): dx = 0, then CNHW2NCHW(w^T * NCHW2CNHW(dy)) at the strides.
        (Dir::BwdData, 95) => {
            if short {
                return Err(miopenStatusUnknownError);
            }
            h.zero(b.x, n * c * isp * es)?;
            ctx.transpose(true, b.y, b.ws, tr(n, k, (oh, ow), (oh, ow), (0, 0), (1, 1)))?;
            let dy_n = n * k * osp;
            let (m, nn, kk) = (c / g, n * osp, k / g);
            let (s, call) = per_group(Shape {
                trans: (true, false),
                mnk: (m, nn, kk),
                ld: (m, nn, nn),
                batch: 1,
                strides: if grouped { (m * kk, kk * nn, m * nn) } else { (0, 0, 0) },
                beta: 0.0,
            });
            ctx.gemm(ctx.desc(s), (b.w, 0), (b.ws, 0), (b.ws, dy_n), call)?;
            ctx.transpose(false, b.ws, b.x, tr(n, c, (ih, iw), (oh, ow), (dy_n, 0), (sh, sw)))
        }
        // GemmBwd1x1_stride1 (`gemm_bwd.cpp:366-470`).
        (Dir::BwdData, 96) if grouped => {
            let (m, nn, kk) = (c / g * fsp, osp, k / g);
            let s = Shape {
                trans: (true, false),
                mnk: (m, nn, kk),
                ld: (m, nn, nn),
                batch: g,
                strides: (m * kk, kk * nn, m * nn),
                beta: 0.0,
            };
            let d = ctx.desc(s);
            for i in 0..n {
                ctx.gemm(d, (b.w, 0), (b.y, i * k * osp), (b.x, i * c * isp), Call::StridedBatched)?;
            }
            Ok(())
        }
        (Dir::BwdData, 96) => {
            let s = Shape {
                trans: (true, false),
                mnk: (c, isp, k),
                ld: (c, isp, isp),
                batch: n,
                strides: (0, k * isp, c * isp),
                beta: 0.0,
            };
            ctx.gemm(ctx.desc(s), (b.w, 0), (b.y, 0), (b.x, 0), Call::StridedBatched)
        }
        // GemmBwdRest (`gemm_bwd.cpp:513-760`): per image, dx = Col2Im(w^T * dy).
        (Dir::BwdData, 97) => {
            if short {
                return Err(miopenStatusUnknownError);
            }
            let (m, nn, kk) = (c / g * fsp, osp, k / g);
            let (s, call) = per_group(Shape {
                trans: (true, false),
                mnk: (m, nn, kk),
                ld: (m, nn, nn),
                batch: 1,
                strides: if grouped { (m * kk, kk * nn, m * nn) } else { (0, 0, 0) },
                beta: 0.0,
            });
            let d = ctx.desc(s);
            for i in 0..n {
                ctx.gemm(d, (b.w, 0), (b.y, i * k * osp), (b.ws, 0), call)?;
                ctx.col2im(b.ws, b.x, i)?;
            }
            Ok(())
        }
        // GemmWrw1x1_stride1 (`gemm_wrw.cpp:170-262`): dw = 0, then dw += dy * x^T over the images.
        (Dir::BwdFilter, 101) => {
            h.zero(b.w, k * (c / g) * fsp * es)?;
            if grouped {
                let (m, nn, kk) = (k / g, c / g * fsp, osp);
                let s = Shape {
                    trans: (false, true),
                    mnk: (m, nn, kk),
                    ld: (kk, kk, nn),
                    batch: g,
                    strides: (m * kk, kk * nn, m * nn),
                    beta: 1.0,
                };
                let d = ctx.desc(s);
                for i in 0..n {
                    ctx.gemm(d, (b.y, i * k * osp), (b.x, i * c * isp), (b.w, 0), Call::StridedBatched)?;
                }
                return Ok(());
            }
            let s = Shape {
                trans: (false, true),
                mnk: (k, c, isp),
                ld: (isp, isp, c),
                batch: n,
                strides: (k * isp, isp * c, 0),
                beta: 1.0,
            };
            ctx.gemm(ctx.desc(s), (b.y, 0), (b.x, 0), (b.w, 0), Call::Sequential)
        }
        // GemmWrwUniversal (`gemm_wrw.cpp:309-524`): dw = 0, then per image dw += dy * Im2Col(x)^T.
        (Dir::BwdFilter, 102) => {
            if ws_req > 0 && (b.ws == 0 || b.ws_size < ws_req) {
                return Err(miopenStatusUnknownError);
            }
            h.zero(b.w, k * (c / g) * fsp * es)?;
            let (m, nn, kk) = (k / g, c / g * fsp, osp);
            let (s, call) = per_group(Shape {
                trans: (false, true),
                mnk: (m, nn, kk),
                ld: (kk, kk, nn),
                batch: 1,
                strides: if grouped { (m * kk, kk * nn, m * nn) } else { (0, 0, 0) },
                beta: 1.0,
            });
            let d = ctx.desc(s);
            for i in 0..n {
                ctx.im2col(b.x, b.ws, i)?;
                ctx.gemm(d, (b.y, i * k * osp), (b.ws, 0), (b.w, 0), call)?;
            }
            Ok(())
        }
        _ => Err(miopenStatusBadParm),
    }
}
