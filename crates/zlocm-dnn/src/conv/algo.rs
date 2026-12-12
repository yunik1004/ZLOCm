//! Convolutions on cuDNN: a problem in cuDNN's roles (forward, backward data or backward filter of `y = conv(x, w)`),
//! its cuDNN descriptors, the algorithms cuDNN's heuristics and benchmarks give, MIOpen's algorithm classes and
//! solution ids for them, and running one, with zlocm's direct kernels (`kernels/conv.cu`) for what cuDNN does not
//! take.

use super::desc::ConvDesc;
use crate::cudnn::{self, CudnnStatus, Desc, Filter, Scale, Tensor, call, cudnn_fns, dt};
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::{self, TensorInfo, linear};
use crate::tensor::{TensorDesc, packed_strides};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::Kernels;

static CONV: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/conv.fatbin")));

cudnn_fns! {
    pub struct ConvFns {
        fn cudnnCreateConvolutionDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnDestroyConvolutionDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnSetConvolutionNdDescriptor(d: Desc, n: c_int, pad: *const c_int, stride: *const c_int,
            dilation: *const c_int, mode: u32, compute: u32) -> CudnnStatus;
        fn cudnnSetConvolutionGroupCount(d: Desc, groups: c_int) -> CudnnStatus;
        fn cudnnSetConvolutionMathType(d: Desc, math: u32) -> CudnnStatus;
        fn cudnnGetConvolutionForwardAlgorithm_v7(h: cudnn::Handle, x: Desc, w: Desc, c: Desc, y: Desc, n: c_int,
            got: *mut c_int, perf: *mut Perf) -> CudnnStatus;
        fn cudnnGetConvolutionBackwardDataAlgorithm_v7(h: cudnn::Handle, w: Desc, dy: Desc, c: Desc, dx: Desc,
            n: c_int, got: *mut c_int, perf: *mut Perf) -> CudnnStatus;
        fn cudnnGetConvolutionBackwardFilterAlgorithm_v7(h: cudnn::Handle, x: Desc, dy: Desc, c: Desc, dw: Desc,
            n: c_int, got: *mut c_int, perf: *mut Perf) -> CudnnStatus;
        fn cudnnFindConvolutionForwardAlgorithmEx(h: cudnn::Handle, x: Desc, xp: *const c_void, w: Desc,
            wp: *const c_void, c: Desc, y: Desc, yp: *mut c_void, n: c_int, got: *mut c_int, perf: *mut Perf,
            ws: *mut c_void, ws_size: usize) -> CudnnStatus;
        fn cudnnFindConvolutionBackwardDataAlgorithmEx(h: cudnn::Handle, w: Desc, wp: *const c_void, dy: Desc,
            dyp: *const c_void, c: Desc, dx: Desc, dxp: *mut c_void, n: c_int, got: *mut c_int, perf: *mut Perf,
            ws: *mut c_void, ws_size: usize) -> CudnnStatus;
        fn cudnnFindConvolutionBackwardFilterAlgorithmEx(h: cudnn::Handle, x: Desc, xp: *const c_void, dy: Desc,
            dyp: *const c_void, c: Desc, dw: Desc, dwp: *mut c_void, n: c_int, got: *mut c_int, perf: *mut Perf,
            ws: *mut c_void, ws_size: usize) -> CudnnStatus;
        fn cudnnGetConvolutionForwardWorkspaceSize(h: cudnn::Handle, x: Desc, w: Desc, c: Desc, y: Desc, algo: u32,
            size: *mut usize) -> CudnnStatus;
        fn cudnnGetConvolutionBackwardDataWorkspaceSize(h: cudnn::Handle, w: Desc, dy: Desc, c: Desc, dx: Desc,
            algo: u32, size: *mut usize) -> CudnnStatus;
        fn cudnnGetConvolutionBackwardFilterWorkspaceSize(h: cudnn::Handle, x: Desc, dy: Desc, c: Desc, dw: Desc,
            algo: u32, size: *mut usize) -> CudnnStatus;
        fn cudnnConvolutionForward(h: cudnn::Handle, alpha: *const c_void, x: Desc, xp: *const c_void, w: Desc,
            wp: *const c_void, c: Desc, algo: u32, ws: *mut c_void, ws_size: usize, beta: *const c_void, y: Desc,
            yp: *mut c_void) -> CudnnStatus;
        fn cudnnConvolutionBackwardData(h: cudnn::Handle, alpha: *const c_void, w: Desc, wp: *const c_void,
            dy: Desc, dyp: *const c_void, c: Desc, algo: u32, ws: *mut c_void, ws_size: usize,
            beta: *const c_void, dx: Desc, dxp: *mut c_void) -> CudnnStatus;
        fn cudnnConvolutionBackwardFilter(h: cudnn::Handle, alpha: *const c_void, x: Desc, xp: *const c_void,
            dy: Desc, dyp: *const c_void, c: Desc, algo: u32, ws: *mut c_void, ws_size: usize,
            beta: *const c_void, dw: Desc, dwp: *mut c_void) -> CudnnStatus;
        fn cudnnConvolutionBackwardBias(h: cudnn::Handle, alpha: *const c_void, dy: Desc, dyp: *const c_void,
            beta: *const c_void, db: Desc, dbp: *mut c_void) -> CudnnStatus;
        fn cudnnAddTensor(h: cudnn::Handle, alpha: *const c_void, b: Desc, bp: *const c_void,
            beta: *const c_void, y: Desc, yp: *mut c_void) -> CudnnStatus;
    }
}

/// `cudnnConvolution{Fwd,BwdData,BwdFilter}AlgoPerf_t`, which share their layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Perf {
    pub algo: u32,
    pub status: CudnnStatus,
    pub time: f32,
    pub memory: usize,
    pub determinism: u32,
    pub math: u32,
    pub reserved: [c_int; 3],
}

/// The operation, in cuDNN's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Fwd = 0,
    BwdData = 1,
    BwdFilter = 2,
}

/// The algorithms of each direction (`CUDNN_CONVOLUTION_*_ALGO_COUNT`).
fn algo_count(dir: Dir) -> usize {
    match dir {
        Dir::Fwd => 8,
        Dir::BwdData => 6,
        Dir::BwdFilter => 7,
    }
}

/// The algorithm id of zlocm's direct kernels.
pub const DIRECT: u32 = 99;

/// The MIOpen algorithm class of cuDNN's algorithm `algo` of `dir` (`miopenConvAlgorithm_t`, whose values the three
/// per-direction enums share).
pub fn class(dir: Dir, algo: u32) -> u32 {
    if algo == DIRECT {
        return miopenConvolutionAlgoDirect;
    }
    match (dir, algo) {
        (Dir::Fwd, 0 | 1) => miopenConvolutionAlgoImplicitGEMM,
        (Dir::Fwd, 2) => miopenConvolutionAlgoGEMM,
        (Dir::Fwd, 3) => miopenConvolutionAlgoDirect,
        (Dir::Fwd, 4 | 5) => miopenConvolutionAlgoFFT,
        (Dir::Fwd, _) => miopenConvolutionAlgoWinograd,
        (Dir::BwdData, 0) => miopenConvolutionAlgoDirect,
        (Dir::BwdData, 1) => miopenConvolutionAlgoImplicitGEMM,
        (Dir::BwdData, 2 | 3) => miopenConvolutionAlgoFFT,
        (Dir::BwdData, _) => miopenConvolutionAlgoWinograd,
        (Dir::BwdFilter, 0 | 3) => miopenConvolutionAlgoDirect,
        (Dir::BwdFilter, 1) => miopenConvolutionAlgoGEMM,
        (Dir::BwdFilter, 5) => miopenConvolutionAlgoWinograd,
        (Dir::BwdFilter, _) => miopenConvolutionAlgoImplicitGEMM,
    }
}

/// The solution id of cuDNN's algorithm `algo` of `dir`: 1000 + 100 * direction + algorithm (99: the direct kernels).
pub fn solution_id(dir: Dir, algo: u32) -> u64 {
    1000 + 100 * dir as u64 + u64::from(algo)
}

/// The direction and algorithm of a solution id.
pub fn decode_solution(id: u64) -> Option<(Dir, u32)> {
    let (d, a) = (id.checked_sub(1000)? / 100, (id % 100) as u32);
    let dir = match d {
        0 => Dir::Fwd,
        1 => Dir::BwdData,
        2 => Dir::BwdFilter,
        _ => return None,
    };
    (a == DIRECT || (a as usize) < algo_count(dir)).then_some((dir, a))
}

/// A convolution in cuDNN's roles: `y = conv(x, w)`, computed in direction `dir`.
#[derive(Clone, Debug)]
pub struct Problem {
    pub dir: Dir,
    pub x: TensorDesc,
    pub w: TensorDesc,
    pub y: TensorDesc,
    pub conv: ConvDesc,
}

/// Pointers of a run, in cuDNN's roles.
#[derive(Clone, Copy)]
pub struct Buffers {
    pub x: u64,
    pub w: u64,
    pub y: u64,
    pub ws: u64,
    pub ws_size: usize,
}

/// The cuDNN descriptors of a problem; `w_packed` when the filter's strides are neither packed NCHW nor NHWC, so it
/// is copied to (or computed in) packed NCHW memory.
struct Built {
    x: Tensor,
    y: Tensor,
    w: Filter,
    conv: Desc,
    w_packed: bool,
}

impl Drop for Built {
    fn drop(&mut self) {
        if let Ok(f) = ConvFns::get() {
            // SAFETY: the descriptor this value made.
            unsafe { (f.cudnnDestroyConvolutionDescriptor)(self.conv) };
        }
    }
}

/// Lengths and strides with one spatial dimension of length 1 added to 1-dimensional convolutions' tensors.
fn spatial2(t: &TensorDesc, spatial: usize) -> (Vec<usize>, Vec<usize>) {
    let (mut l, mut s) = (t.lens.clone(), t.strides.clone());
    if spatial == 1 {
        l.push(1);
        s.push(1);
    }
    (l, s)
}

/// Whether `lens`/`strides` are packed with channels last (N, spatial..., C).
fn is_nhwc(lens: &[usize], strides: &[usize]) -> bool {
    let n = lens.len();
    let mut order: Vec<usize> = vec![0];
    order.extend(2..n);
    order.push(1);
    let mut s = 1;
    for &d in order.iter().rev() {
        if lens[d] != 1 && strides[d] != s {
            return false;
        }
        s *= lens[d];
    }
    true
}

impl Problem {
    /// The cuDNN data type of the problem; `miopenStatusUnsupportedOp` for what cuDNN's convolutions lack.
    fn cudnn_type(&self) -> R<u32> {
        cudnn::data_type(self.x.dtype)
    }

    /// Whether convolutions of this data type compute in float with tensor cores allowed.
    fn low_precision(&self) -> bool {
        matches!(self.x.dtype, miopenHalf | miopenBFloat16)
    }

    fn build(&self, math: u32) -> R<Built> {
        let f = ConvFns::get()?;
        let t = self.cudnn_type()?;
        let sd = self.conv.spatial();
        let (xl, xs) = spatial2(&self.x, sd);
        let (yl, ys) = spatial2(&self.y, sd);
        let (wl, ws) = spatial2(&self.w, sd);
        let x = Tensor::with(&xl, &xs, t)?;
        let y = Tensor::with(&yl, &ys, if self.x.dtype == miopenInt8 { cudnn::data_type(self.y.dtype)? } else { t })?;
        let (format, w_packed) = if ws == packed_strides(&wl, 1) || wl.iter().skip(1).all(|&l| l == 1) {
            (cudnn::FORMAT_NCHW, false)
        } else if is_nhwc(&wl, &ws) {
            (cudnn::FORMAT_NHWC, false)
        } else {
            (cudnn::FORMAT_NCHW, true)
        };
        let w = Filter::new(&wl, t, format)?;
        let mut pads = self.conv.pads.clone();
        let mut strides = self.conv.strides.clone();
        let mut dils = self.conv.dilations.clone();
        if sd == 1 {
            pads.push(0);
            strides.push(1);
            dils.push(1);
        }
        let compute = match self.x.dtype {
            miopenDouble => dt::DOUBLE,
            miopenInt8 => dt::INT32,
            _ => dt::FLOAT,
        };
        let mut d = std::ptr::null_mut();
        call!(f.cudnnCreateConvolutionDescriptor(&mut d))?;
        let built = Built { x, y, w, conv: d, w_packed };
        // CUDNN_CROSS_CORRELATION (1): MIOpen's convolutions do not flip the filter.
        call!(f.cudnnSetConvolutionNdDescriptor(
            d,
            pads.len() as c_int,
            pads.as_ptr(),
            strides.as_ptr(),
            dils.as_ptr(),
            1,
            compute
        ))?;
        call!(f.cudnnSetConvolutionGroupCount(d, self.conv.groups.max(1)))?;
        call!(f.cudnnSetConvolutionMathType(d, math))?;
        Ok(built)
    }

    /// The math type cuDNN may use: FMA for float and double (as MIOpen computes them, no TF32), any for half types.
    fn default_math(&self) -> u32 {
        if self.low_precision() { 0 } else { 3 }
    }

    /// Whether a cuDNN algorithm result is one MIOpen's numerics allow: TF32 tensor-op math only for half types.
    fn math_ok(&self, p: &Perf) -> bool {
        self.low_precision() || p.math == 3 || (p.math == 0 && self.x.dtype == miopenDouble)
    }

    /// The key of the problem in the algorithm caches.
    fn key(&self) -> String {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}",
            self.dir,
            (self.x.dtype, &self.x.lens, &self.x.strides),
            (&self.w.lens, &self.w.strides),
            (self.y.dtype, &self.y.lens, &self.y.strides),
            self.conv.pads,
            self.conv.strides,
            self.conv.dilations,
            self.conv.groups,
        )
    }

    /// cuDNN's heuristic ranking of its algorithms for the problem (successful ones whose math MIOpen's numerics
    /// allow, deterministic ones only when the descriptor asks), cached.
    pub fn heuristics(&self, h: &mut Handle) -> Vec<Perf> {
        static CACHE: Mutex<Option<HashMap<String, Vec<Perf>>>> = Mutex::new(None);
        let key = self.key();
        if let Some(v) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().get(&key) {
            return v.clone();
        }
        let v = self.query(h).unwrap_or_default();
        CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(key, v.clone());
        v
    }

    fn query(&self, h: &mut Handle) -> R<Vec<Perf>> {
        let f = ConvFns::get()?;
        let b = self.build(self.default_math())?;
        let ch = h.cudnn()?;
        let n = algo_count(self.dir) * 2;
        let mut perf = vec![Perf::default(); n];
        let mut got = 0;
        let (x, y, w, c) = (b.x.0, b.y.0, b.w.0, b.conv);
        let p = perf.as_mut_ptr();
        match self.dir {
            Dir::Fwd => call!(f.cudnnGetConvolutionForwardAlgorithm_v7(ch, x, w, c, y, n as c_int, &mut got, p)),
            Dir::BwdData => {
                call!(f.cudnnGetConvolutionBackwardDataAlgorithm_v7(ch, w, y, c, x, n as c_int, &mut got, p))
            }
            Dir::BwdFilter => {
                call!(f.cudnnGetConvolutionBackwardFilterAlgorithm_v7(ch, x, y, c, w, n as c_int, &mut got, p))
            }
        }?;
        perf.truncate(got.max(0) as usize);
        let det = self.conv.deterministic == 1;
        perf.retain(|p| p.status == 0 && self.math_ok(p) && (!det || p.determinism == 1));
        // One entry per algorithm (cuDNN lists an algorithm once per math type).
        let mut seen = Vec::new();
        perf.retain(|p| {
            let new = !seen.contains(&p.algo);
            seen.push(p.algo);
            new
        });
        Ok(perf)
    }

    /// The workspace cuDNN's algorithm `algo` takes for the problem (none for the direct kernels).
    pub fn workspace(&self, h: &mut Handle, algo: u32) -> R<usize> {
        if algo == DIRECT {
            return Ok(0);
        }
        let math = self.heuristics(h).iter().find(|p| p.algo == algo).map_or(self.default_math(), |p| p.math);
        let f = ConvFns::get()?;
        let b = self.build(math)?;
        let ch = h.cudnn()?;
        let mut size = 0;
        let (x, y, w, c) = (b.x.0, b.y.0, b.w.0, b.conv);
        match self.dir {
            Dir::Fwd => call!(f.cudnnGetConvolutionForwardWorkspaceSize(ch, x, w, c, y, algo, &mut size)),
            Dir::BwdData => call!(f.cudnnGetConvolutionBackwardDataWorkspaceSize(ch, w, y, c, x, algo, &mut size)),
            Dir::BwdFilter => {
                call!(f.cudnnGetConvolutionBackwardFilterWorkspaceSize(ch, x, y, c, w, algo, &mut size))
            }
        }?;
        Ok(size + if b.w_packed { self.w.elements() * self.w.type_size() + 256 } else { 0 })
    }

    /// The workspace `miopenConvolution*GetWorkSpaceSize` reports: the most any of cuDNN's four best algorithms takes
    /// (each at most 256 MiB, of which there may be none: the direct kernels need no workspace).
    pub fn max_workspace(&self, h: &mut Handle) -> usize {
        const CAP: usize = 256 << 20;
        let perf = self.heuristics(h);
        perf.iter().take(4).filter_map(|p| self.workspace(h, p.algo).ok()).filter(|&w| w <= CAP).max().unwrap_or(0)
    }

    /// The algorithms a run may use, best first: those of MIOpen class `class` (any when `None`) that fit `ws_size`,
    /// then the other ones that fit, then the direct kernels.
    pub fn candidates(&self, h: &mut Handle, class_wanted: Option<u32>, ws_size: usize) -> Vec<u32> {
        let perf = self.heuristics(h);
        let fits: Vec<u32> =
            perf.iter().filter(|p| self.workspace(h, p.algo).is_ok_and(|w| w <= ws_size)).map(|p| p.algo).collect();
        let mut out: Vec<u32> =
            fits.iter().copied().filter(|&a| class_wanted.is_none_or(|c| class(self.dir, a) == c)).collect();
        let rest: Vec<u32> = fits.iter().copied().filter(|a| !out.contains(a)).collect();
        out.extend(rest);
        out.push(DIRECT);
        out
    }

    /// Runs the problem with the first of `algos` that succeeds: `out = alpha * result + beta * out`.
    pub fn run(&self, h: &mut Handle, algos: &[u32], b: Buffers, alpha: f64, beta: f64) -> R {
        let mut last = miopenStatusUnsupportedOp;
        for &a in algos {
            match self.run_one(h, a, b, alpha, beta) {
                Ok(()) => return Ok(()),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// Runs cuDNN's algorithm `algo` (or the direct kernels).
    pub fn run_one(&self, h: &mut Handle, algo: u32, b: Buffers, alpha: f64, beta: f64) -> R {
        if algo == DIRECT {
            return self.direct(h, b, alpha, beta);
        }
        let f = ConvFns::get()?;
        let math = self.heuristics(h).iter().find(|p| p.algo == algo).map_or(self.default_math(), |p| p.math);
        let built = self.build(math)?;
        let t = self.cudnn_type()?;
        let (al, be) = (Scale::new(alpha, t), Scale::new(beta, t));
        let ch = h.cudnn()?;
        let (x, y, w, c) = (built.x.0, built.y.0, built.w.0, built.conv);
        let mut ws = (b.ws, b.ws_size);
        // A filter cuDNN cannot take as strided goes through packed memory at the workspace's end.
        let wbytes = self.w.elements() * self.w.type_size();
        let mut wp = b.w;
        if built.w_packed {
            let need = wbytes + 256;
            if ws.1 < need {
                return Err(miopenStatusBadParm);
            }
            ws.1 -= need;
            wp = (b.ws + ws.1 as u64).next_multiple_of(256);
            if self.dir != Dir::BwdFilter || beta != 0.0 {
                let packed = self.packed_w();
                crate::kernels::copy_scaled(h, &self.w, b.w, &packed, wp, 1.0, 0.0)?;
            }
        }
        let (wsp, wss) = (ws.0 as *mut c_void, ws.1);
        let r = match self.dir {
            Dir::Fwd => call!(f.cudnnConvolutionForward(
                ch,
                al.ptr(),
                x,
                b.x as *const c_void,
                w,
                wp as *const c_void,
                c,
                algo,
                wsp,
                wss,
                be.ptr(),
                y,
                b.y as *mut c_void
            )),
            Dir::BwdData => call!(f.cudnnConvolutionBackwardData(
                ch,
                al.ptr(),
                w,
                wp as *const c_void,
                y,
                b.y as *const c_void,
                c,
                algo,
                wsp,
                wss,
                be.ptr(),
                x,
                b.x as *mut c_void
            )),
            Dir::BwdFilter => call!(f.cudnnConvolutionBackwardFilter(
                ch,
                al.ptr(),
                x,
                b.x as *const c_void,
                y,
                b.y as *const c_void,
                c,
                algo,
                wsp,
                wss,
                be.ptr(),
                w,
                wp as *mut c_void
            )),
        };
        r?;
        if built.w_packed && self.dir == Dir::BwdFilter {
            crate::kernels::copy_scaled(h, &self.packed_w(), wp, &self.w, b.w, 1.0, 0.0)?;
        }
        Ok(())
    }

    fn packed_w(&self) -> TensorDesc {
        TensorDesc { strides: packed_strides(&self.w.lens, 1), vector: 1, ..self.w.clone() }
    }

    /// Benchmarks cuDNN's algorithms on the program's buffers (cuDNN's Find: it runs each, writing the output), best
    /// first; the direct kernels when cuDNN has none.
    pub fn find(&self, h: &mut Handle, b: Buffers) -> R<Vec<Perf>> {
        let f = ConvFns::get()?;
        let built = self.build(self.default_math())?;
        if built.w_packed {
            return Ok(self.heuristics(h));
        }
        let ch = h.cudnn()?;
        let n = algo_count(self.dir) * 2;
        let mut perf = vec![Perf::default(); n];
        let mut got = 0;
        let (x, y, w, c) = (built.x.0, built.y.0, built.w.0, built.conv);
        let p = perf.as_mut_ptr();
        let (ws, wss) = (b.ws as *mut c_void, b.ws_size);
        let r = match self.dir {
            Dir::Fwd => call!(f.cudnnFindConvolutionForwardAlgorithmEx(
                ch,
                x,
                b.x as *const c_void,
                w,
                b.w as *const c_void,
                c,
                y,
                b.y as *mut c_void,
                n as c_int,
                &mut got,
                p,
                ws,
                wss
            )),
            Dir::BwdData => call!(f.cudnnFindConvolutionBackwardDataAlgorithmEx(
                ch,
                w,
                b.w as *const c_void,
                y,
                b.y as *const c_void,
                c,
                x,
                b.x as *mut c_void,
                n as c_int,
                &mut got,
                p,
                ws,
                wss
            )),
            Dir::BwdFilter => call!(f.cudnnFindConvolutionBackwardFilterAlgorithmEx(
                ch,
                x,
                b.x as *const c_void,
                y,
                b.y as *const c_void,
                c,
                w,
                b.w as *mut c_void,
                n as c_int,
                &mut got,
                p,
                ws,
                wss
            )),
        };
        if r.is_err() {
            return Ok(self.heuristics(h));
        }
        perf.truncate(got.max(0) as usize);
        let det = self.conv.deterministic == 1;
        perf.retain(|p| p.status == 0 && self.math_ok(p) && (!det || p.determinism == 1) && p.memory <= wss);
        let mut seen = Vec::new();
        perf.retain(|p| {
            let new = !seen.contains(&p.algo);
            seen.push(p.algo);
            new
        });
        Ok(perf)
    }

    /// Runs zlocm's direct kernels (`kernels/conv.cu`).
    fn direct(&self, h: &Handle, b: Buffers, alpha: f64, beta: f64) -> R {
        #[repr(C)]
        #[derive(Clone, Copy, Default)]
        struct Params {
            groups: i32,
            pad: [i32; 3],
            stride: [i32; 3],
            dilation: [i32; 3],
        }
        let sd = self.conv.spatial();
        if sd > 3 {
            return Err(miopenStatusUnsupportedOp);
        }
        let five = |t: &TensorDesc| -> R<TensorInfo> {
            let (mut l, mut s) = (t.lens.clone(), t.strides.clone());
            while l.len() < 5 {
                l.push(1);
                s.push(1);
            }
            TensorInfo::new(&l, &s)
        };
        let (xi, wi, yi) = (five(&self.x)?, five(&self.w)?, five(&self.y)?);
        let mut p = Params { groups: self.conv.groups.max(1), pad: [0; 3], stride: [1; 3], dilation: [1; 3] };
        for i in 0..sd {
            p.pad[i] = self.conv.pads[i];
            p.stride[i] = self.conv.strides[i];
            p.dilation[i] = self.conv.dilations[i];
        }
        let (name, n) = match self.dir {
            Dir::Fwd => ("conv_fwd", yi.numel()),
            Dir::BwdData => ("conv_bwd_data", xi.numel()),
            Dir::BwdFilter => ("conv_bwd_weights", wi.numel()),
        };
        let name = match (self.x.dtype, self.y.dtype) {
            (miopenInt8, miopenInt32) if self.dir == Dir::Fwd => "conv_fwd_i8_i32".to_string(),
            (miopenInt8, miopenFloat) if self.dir == Dir::Fwd => "conv_fwd_i8_f32".to_string(),
            (t, u) if t == u => format!("{name}{}", kernels::suffix(t)?),
            _ => return Err(miopenStatusUnsupportedOp),
        };
        let shape = linear(n);
        // SAFETY: the buffers are the problem's tensors, as the caller's descriptors say.
        unsafe {
            if self.x.dtype == miopenDouble {
                kernels::launch(
                    &CONV,
                    h,
                    &name,
                    shape,
                    &zlocm_kernels::args![xi, b.x, wi, b.w, yi, b.y, p, alpha, beta],
                )
            } else {
                let (a, be) = (alpha as f32, beta as f32);
                kernels::launch(&CONV, h, &name, shape, &zlocm_kernels::args![xi, b.x, wi, b.w, yi, b.y, p, a, be])
            }
        }
    }
}

/// `y = alpha * b + beta * y` with `b` broadcast over `y` (cuDNN's AddTensor).
pub fn add_tensor(h: &mut Handle, alpha: f64, b: &TensorDesc, bp: u64, beta: f64, y: &TensorDesc, yp: u64) -> R {
    let f = ConvFns::get()?;
    let t = cudnn::data_type(y.dtype)?;
    let n = y.lens.len().max(4);
    let (bd, yd) = (Tensor::new(b, n, None)?, Tensor::new(y, n, None)?);
    let (al, be) = (Scale::new(alpha, t), Scale::new(beta, t));
    let ch = h.cudnn()?;
    call!(f.cudnnAddTensor(ch, al.ptr(), bd.0, bp as *const c_void, be.ptr(), yd.0, yp as *mut c_void))
}

/// `db = alpha * (dy summed over all but the channels) + beta * db` (cuDNN's ConvolutionBackwardBias).
pub fn backward_bias(h: &mut Handle, alpha: f64, dy: &TensorDesc, dyp: u64, beta: f64, db: &TensorDesc, dbp: u64) -> R {
    let f = ConvFns::get()?;
    let t = cudnn::data_type(dy.dtype)?;
    let n = dy.lens.len().max(4);
    // The bias as 1 x C x 1 x ...: MIOpen's bias descriptors may be 1-dimensional or 1 x C x 1 x 1.
    let c = dy.lens.get(1).copied().unwrap_or(1);
    let mut lens = vec![1; n];
    lens[1] = c;
    check_bias(db, c)?;
    let bd = Tensor::with(&lens, &packed_strides(&lens, 1), cudnn::data_type(db.dtype)?)?;
    let yd = Tensor::new(dy, n, None)?;
    let (al, be) = (Scale::new(alpha, t), Scale::new(beta, t));
    let ch = h.cudnn()?;
    call!(f.cudnnConvolutionBackwardBias(ch, al.ptr(), yd.0, dyp as *const c_void, be.ptr(), bd.0, dbp as *mut c_void))
}

fn check_bias(db: &TensorDesc, c: usize) -> R {
    crate::entry::check(db.elements() == c, "bias length differs from the channels")
}
