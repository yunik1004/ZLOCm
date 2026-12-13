//! Convolutions on cuDNN: a problem in cuDNN's roles (forward, backward data or backward filter of `y = conv(x, w)`),
//! its cuDNN descriptors, the algorithms cuDNN's heuristics and benchmarks give, MIOpen's algorithm classes and
//! solution ids for them, and running one, with zlocm's direct kernels (`kernels/conv.cu`) for what cuDNN does not
//! take.

use super::desc::ConvDesc;
use crate::cudnn::{self, CudnnStatus, Desc, Filter, Scale, Tensor, call, cudnn_fns, dt};
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::{self, linear};
use crate::tensor::{TensorDesc, packed_strides};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenF8RoundingMode_t;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::Kernels;

pub(crate) static CONV: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/conv.fatbin")));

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

/// `conv::IsAlgorithmDisabled` (`solver_finders.cpp:413`): the class's `MIOPEN_DEBUG_CONV_*` switch is set false.
pub fn class_disabled(class: u32) -> bool {
    crate::env::disabled(match class {
        miopenConvolutionAlgoGEMM => "MIOPEN_DEBUG_CONV_GEMM",
        miopenConvolutionAlgoDirect => "MIOPEN_DEBUG_CONV_DIRECT",
        miopenConvolutionAlgoFFT => "MIOPEN_DEBUG_CONV_FFT",
        miopenConvolutionAlgoWinograd => "MIOPEN_DEBUG_CONV_WINOGRAD",
        miopenConvolutionAlgoImplicitGEMM => "MIOPEN_DEBUG_CONV_IMPLICIT_GEMM",
        _ => return true,
    })
}

/// Whether the naive solvers of `dir` are on: not turned off by the direction's
/// `MIOPEN_DEBUG_CONV_DIRECT_NAIVE_CONV_FWD` / `_BWD` / `_WRW`, unless the program sets
/// `miopen::debug::AlwaysEnableConvDirectNaive` (`conv_direct_naive_conv_fwd.cpp:43`).
pub fn naive_enabled(dir: Dir) -> bool {
    crate::cxx_api::debug_switch("_ZN6miopen5debug27AlwaysEnableConvDirectNaiveE")
        || !crate::env::disabled(match dir {
            Dir::Fwd => "MIOPEN_DEBUG_CONV_DIRECT_NAIVE_CONV_FWD",
            Dir::BwdData => "MIOPEN_DEBUG_CONV_DIRECT_NAIVE_CONV_BWD",
            Dir::BwdFilter => "MIOPEN_DEBUG_CONV_DIRECT_NAIVE_CONV_WRW",
        })
}

/// Whether MIOpen's switches leave cuDNN's algorithm `algo` of `dir` to run: its class is not disabled
/// (`class_disabled`), and the direct kernels only while the naive solvers are on (`naive_enabled`).
pub fn enabled(dir: Dir, algo: u32) -> bool {
    !class_disabled(class(dir, algo)) && (algo != DIRECT || naive_enabled(dir))
}

/// `GetEnvFindOnlySolver` (`find_controls.cpp:120`): the solvers `MIOPEN_DEBUG_FIND_ONLY_SOLVER` restricts Find to,
/// ids or names separated by `;`, `None` when unset; a value naming no solver fails Find with
/// `miopenStatusBadParm`.
fn find_only_solvers() -> R<Option<Vec<u64>>> {
    let Some(v) = crate::env::string("MIOPEN_DEBUG_FIND_ONLY_SOLVER").filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for kinder in v.split(';') {
        let id = match kinder.parse::<u64>() {
            Ok(n) if n != 0 => crate::solvers::by_id(n).map(|_| n),
            _ => crate::solvers::by_name(kinder).map(|e| e.id),
        };
        let Some(id) = id else {
            let msg = format!("Invalid value of MIOPEN_DEBUG_FIND_ONLY_SOLVER: {kinder}");
            return Err(crate::errors::throw(crate::entry::BAD_PARM, "find_controls.cpp", 146, &msg));
        };
        out.push(id);
    }
    Ok(Some(out))
}

/// Whether Find may evaluate solver `id`: `MIOPEN_DEBUG_FIND_ONLY_SOLVER` names it, or is unset.
pub fn find_allows(id: u64) -> R<bool> {
    Ok(find_only_solvers()?.is_none_or(|ids| ids.contains(&id)))
}

/// `MIOPEN_DEBUG_COMPILE_ONLY`: Find searches, then fails with `miopenStatusGpuOperationsSkipped`
/// (`convolutionocl.cpp:527`).
pub fn compile_only() -> R {
    if !crate::env::enabled("MIOPEN_DEBUG_COMPILE_ONLY") {
        return Ok(());
    }
    let msg = "MIOPEN_DEBUG_COMPILE_ONLY is enabled, escaping forward convolution. Search skipped.";
    Err(crate::errors::throw(
        zlocm_dnn_sys::miopenStatus_t::miopenStatusGpuOperationsSkipped,
        "ocl/convolutionocl.cpp",
        529,
        msg,
    ))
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

/// The cuDNN descriptors of a problem.
struct Built {
    x: Tensor,
    y: Tensor,
    w: Filter,
    conv: Desc,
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
        let format =
            if is_nhwc(&wl, &ws) && ws != packed_strides(&wl, 1) { cudnn::FORMAT_NHWC } else { cudnn::FORMAT_NCHW };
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
        let built = Built { x, y, w, conv: d };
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

    /// The key of the problem on CUDA device `device` in the algorithm caches.
    fn key(&self, device: i32) -> String {
        format!(
            "{device}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}",
            self.dir,
            (self.x.dtype, &self.x.lens, &self.x.strides),
            (&self.w.lens, &self.w.strides),
            (self.y.dtype, &self.y.lens, &self.y.strides),
            self.conv.pads,
            self.conv.strides,
            self.conv.dilations,
            self.conv.groups,
            self.conv.is_deterministic(),
        )
    }

    /// cuDNN's heuristic ranking of its algorithms for the problem (successful ones whose math MIOpen's numerics
    /// allow, deterministic ones only when the descriptor asks), cached.
    pub fn heuristics(&self, h: &mut Handle) -> Vec<Perf> {
        static CACHE: Mutex<Option<HashMap<String, Vec<Perf>>>> = Mutex::new(None);
        let Ok(device) = h.device() else { return Vec::new() };
        let key = self.key(device);
        if let Some(v) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().get(&key) {
            return v.clone();
        }
        let v = self.query(h).unwrap_or_default();
        CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(key, v.clone());
        v
    }

    fn query(&self, h: &mut Handle) -> R<Vec<Perf>> {
        if self.naive_only() {
            return Ok(Vec::new());
        }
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
        let det = self.conv.is_deterministic();
        perf.retain(|p| p.status == 0 && self.math_ok(p) && (!det || p.determinism == 1) && enabled(self.dir, p.algo));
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
        Ok(size)
    }

    /// The workspace `miopenConvolution*GetWorkSpaceSize` reports, as `ConvolutionDescriptor::GetWorkSpaceSize`
    /// (`convolution.cpp:404-469`): in the fast find mode the best solution's; otherwise (no find-db record, so the
    /// hybrid modes fall down to the normal path) the most any applicable solution takes, here any of cuDNN's
    /// algorithms for the problem and the direct kernels (none).
    pub fn max_workspace(&self, h: &mut Handle) -> usize {
        let perf = self.heuristics(h);
        if self.conv.find_mode == 2 {
            return perf.first().and_then(|p| self.workspace(h, p.algo).ok()).unwrap_or(0);
        }
        perf.iter().filter_map(|p| self.workspace(h, p.algo).ok()).max().unwrap_or(0)
    }

    /// The algorithms a run may use, best first: those of MIOpen class `class` (any when `None`) that fit `ws_size`,
    /// then the other ones that fit, then the direct kernels; only those MIOpen's switches leave (`enabled`).
    pub fn candidates(&self, h: &mut Handle, class_wanted: Option<u32>, ws_size: usize) -> Vec<u32> {
        let perf = self.heuristics(h);
        let fits: Vec<u32> =
            perf.iter().filter(|p| self.workspace(h, p.algo).is_ok_and(|w| w <= ws_size)).map(|p| p.algo).collect();
        let mut out: Vec<u32> =
            fits.iter().copied().filter(|&a| class_wanted.is_none_or(|c| class(self.dir, a) == c)).collect();
        let rest: Vec<u32> = fits.iter().copied().filter(|a| !out.contains(a)).collect();
        out.extend(rest);
        if enabled(self.dir, DIRECT) {
            out.push(DIRECT);
        }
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
        let (ws, wp) = ((b.ws, b.ws_size), b.w);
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
        Ok(())
    }

    /// Whether only MIOpen's direct naive convolutions take the problem: int8, 8-bit floating or cast tensors
    /// (cuDNN's int8 convolutions saturate and its 8-bit floats are not FNUZ), or a filter neither packed NCHW nor
    /// NHWC, which cuDNN's filter descriptors cannot describe and MIOpen's naive kernels read in place.
    pub fn naive_only(&self) -> bool {
        let sd = self.conv.spatial();
        let (wl, ws) = spatial2(&self.w, sd);
        let filter_ok = ws == packed_strides(&wl, 1) || wl.iter().skip(1).all(|&l| l == 1) || is_nhwc(&wl, &ws);
        if !filter_ok {
            return true;
        }
        let ts = [&self.x, &self.w, &self.y];
        ts.iter().any(|t| matches!(t.dtype, miopenInt8 | miopenFloat8_fnuz | miopenBFloat8_fnuz) || t.cast.is_some())
    }

    /// Whether the problem is one of `fp8_naive_conv.cpp`'s: an 8-bit floating or cast tensor
    /// (`IsFp8() || IsTensorsCasted() || IsBfp8()`, `conv_direct_naive_conv.cpp:235`).
    pub fn is_f8(&self) -> bool {
        [&self.x, &self.w, &self.y]
            .iter()
            .any(|t| matches!(t.dtype, miopenFloat8_fnuz | miopenBFloat8_fnuz) || t.cast.is_some())
    }

    /// What MIOpen's naive solvers' `GetSolution` and `PrepareInvoker` make of the problem: zlocm's kernel, with its
    /// arguments; else MIOpen's failure (`miopenStatusUnknownError`). `ConvDirectNaiveConvKernelName`
    /// (`conv_direct_naive_conv.cpp:124-222`) names the kernel by direction, layout (NCHW / NCDHW or NHWC / NDHWC,
    /// every tensor; else "unsupported tensor layout", or the grid's "Unsupported layout" first in forward and
    /// backward data) and types: float, half or bfloat16 throughout, or forward int8 data and filter with int8, int32
    /// or float output (`naive_conv.cpp`); an 8-bit floating or cast tensor anywhere takes `fp8_naive_conv.cpp`'s
    /// (`conv_f8_*`, the third value: the types and rounding). Where MIOpen 7.2.4 has no such kernel by mistake (the
    /// 8-bit floating and cast kernels are named `naive_conv_nonpacked_*`, `fp8_kern_types.h:61-63`, while the solver
    /// asks for `naive_conv_ab_nonpacked_*`, `hipoc_kernel.hpp:225-231`; `naive_conv.cpp:2146-2196` defines no
    /// 3-dimensional int8-output kernel) zlocm runs the convolution (docs/ARCHITECTURE.md). With `fallback`, double
    /// problems (MIOpen's naive solvers never take them) run too, as zlocm's last resort for other solvers.
    pub fn naive_kernel(&self, fallback: bool) -> R<(&'static str, NaiveParams, Option<F8Types>)> {
        use zlocm_dnn_sys::miopenTensorLayout_t::*;
        let fail = |line: u32, msg: &str| crate::errors::throw(miopenStatusUnknownError, SOLVER_CPP, line, msg);
        let (x, w, y) = (unit_width(&self.x), unit_width(&self.w), unit_width(&self.y));
        let three = x.lens.len() == 5;
        let (dir, layout_line) = match (self.dir, three) {
            (Dir::Fwd, false) => ("fwd", 371),
            (Dir::Fwd, true) => ("fwd", 519),
            (Dir::BwdData, false) => ("bwd", 878),
            (Dir::BwdData, true) => ("bwd", 1028),
            (Dir::BwdFilter, _) => ("wrw", 167),
        };
        let layouts = [&x, &w, &y].map(|t| t.layout_enum());
        let nhwc = if layouts.iter().all(|&l| matches!(l, Some(miopenTensorNCHW | miopenTensorNCDHW))) {
            false
        } else if layouts.iter().all(|&l| matches!(l, Some(miopenTensorNHWC | miopenTensorNDHWC))) {
            true
        } else {
            let msg = if layout_line == 167 { "unsupported tensor layout" } else { "Unsupported layout" };
            return Err(fail(layout_line, msg));
        };
        let layout = match (nhwc, three) {
            (false, false) => "nchw",
            (false, true) => "ncdhw",
            (true, false) => "nhwc",
            (true, true) => "ndhwc",
        };
        let (tx, tw, ty) = (self.x.dtype, self.w.dtype, self.y.dtype);
        let params = self.naive_params(&x, &w, &y, nhwc);
        let no_kernel = || {
            let msg = format!(
                "Failed to get function: naive_conv_ab_nonpacked_{dir}_{layout}_{}_{}_{}",
                type_name(tx),
                type_name(tw),
                type_name(ty)
            );
            crate::errors::throw(miopenStatusUnknownError, "include/miopen/hipoc_kernel.hpp", 228, &msg)
        };
        if self.is_f8() {
            let known = |t: u32| {
                matches!(
                    t,
                    miopenFloat
                        | miopenHalf
                        | miopenBFloat16
                        | miopenInt8
                        | miopenInt32
                        | miopenDouble
                        | miopenFloat8_fnuz
                        | miopenBFloat8_fnuz
                )
            };
            if ![tx, tw, ty].into_iter().all(known) {
                return Err(no_kernel());
            }
            let mode = crate::env::num("MIOPEN_DEBUG_CONVOLUTION_ATTRIB_FP8_ROUNDING_MODE")
                .map_or(self.conv.fp8_rounding, |m| m as i32);
            let seed = crate::env::num("MIOPEN_DEBUG_CONVOLUTION_ATTRIB_FP8_ROUNDING_SEED")
                .map_or(self.conv.fp8_seed, |s| s as u32);
            let cast = |t: &TensorDesc| t.cast.map_or(-1, |c| c as i32);
            let types = F8Types {
                tx: tx as i32,
                tw: tw as i32,
                ty: ty as i32,
                cx: cast(&self.x),
                cw: cast(&self.w),
                cy: cast(&self.y),
                stoch: (mode == miopenF8RoundingMode_t::miopenF8RoundingModeStochastic as i32) as i32,
                seed,
            };
            let name = match self.dir {
                Dir::Fwd => "conv_f8_fwd",
                Dir::BwdData => "conv_f8_bwd_data",
                Dir::BwdFilter => "conv_f8_bwd_weights",
            };
            return Ok((name, params, Some(types)));
        }
        // `conv::ProblemDescription`'s in and out: x and y forward, y and x backward.
        let (ti, to) = if self.dir == Dir::Fwd { (tx, ty) } else { (ty, tx) };
        let all = |t: u32| ti == t && tw == t && to == t;
        let int8_with = |t: u32| self.dir == Dir::Fwd && ti == miopenInt8 && tw == miopenInt8 && to == t;
        let name = match self.dir {
            _ if int8_with(miopenInt8) => "conv_fwd_i8_i8",
            _ if int8_with(miopenInt32) => "conv_fwd_i8_i32",
            _ if int8_with(miopenFloat) => "conv_fwd_i8_f32",
            Dir::Fwd if all(miopenFloat) => "conv_fwd_f32",
            Dir::Fwd if all(miopenHalf) => "conv_fwd_f16",
            Dir::Fwd if all(miopenBFloat16) => "conv_fwd_bf16",
            Dir::Fwd if fallback && all(miopenDouble) => "conv_fwd_f64",
            Dir::BwdData if all(miopenFloat) => "conv_bwd_data_f32",
            Dir::BwdData if all(miopenHalf) => "conv_bwd_data_f16",
            Dir::BwdData if all(miopenBFloat16) => "conv_bwd_data_bf16",
            Dir::BwdData if fallback && all(miopenDouble) => "conv_bwd_data_f64",
            Dir::BwdFilter if all(miopenFloat) => "conv_bwd_weights_f32",
            Dir::BwdFilter if all(miopenHalf) => "conv_bwd_weights_f16",
            Dir::BwdFilter if all(miopenBFloat16) => "conv_bwd_weights_bf16",
            Dir::BwdFilter if fallback && all(miopenDouble) => "conv_bwd_weights_f64",
            _ => return Err(no_kernel()),
        };
        Ok((name, params, None))
    }

    /// The figures and strides of the naive kernels: each tensor's own stride per dimension, the group's that of C
    /// times C per group (K for y and the filter). MIOpen's invokers (`GetConv{2,3}D{FWD,BWD,WRW}Solution`,
    /// `conv_direct_naive_conv.cpp:336-1100`) pass the stride left of C divided by the group count as the group's
    /// (`SplitStrideCtoGC`) and every array sorted ascending (`MakeStrideArray`), which misreads tensors that are not
    /// packed; zlocm reads them as their strides say (docs/ARCHITECTURE.md). Strides of 1 where an output (stride) or
    /// filter (dilation) dimension has length 1 (`GetAdjustedConvolution*`).
    fn naive_params(&self, x: &TensorDesc, w: &TensorDesc, y: &TensorDesc, nhwc: bool) -> NaiveParams {
        let three = x.lens.len() == 5;
        let g = self.conv.groups.max(1) as u64;
        let kg = y.lens[1] as u64 / g;
        let cg = x.lens[1] as u64 / g;
        // Roles: n, g, c (or k), d, h, w for x and y; g, k, c, z, y, x for the filter (a 2-dimensional depth 0).
        let roles = |t: &TensorDesc, per_group: u64, filter: bool| {
            let s: Vec<u64> = t.strides.iter().map(|&s| s as u64).collect();
            let sp = if three { [s[2], s[3], s[4]] } else { [0, s[2], s[3]] };
            if filter {
                [s[0].wrapping_mul(per_group), s[0], s[1], sp[0], sp[1], sp[2]]
            } else {
                [s[0], s[1].wrapping_mul(per_group), s[1], sp[0], sp[1], sp[2]]
            }
        };
        let sp = |t: &TensorDesc| -> [i32; 3] {
            let l = &t.lens[2..];
            if three { [l[0] as i32, l[1] as i32, l[2] as i32] } else { [1, l[0] as i32, l[1] as i32] }
        };
        // A 1-dimensional convolution's figures are the height's; the unit width's are 0 and 1.
        let conv3 = |v: &[i32], fill: i32| -> [i32; 3] {
            match v.len() {
                1 => [fill, v[0], fill],
                2 => [fill, v[0], v[1]],
                _ => [v[0], v[1], v[2]],
            }
        };
        let (i, o, f) = (sp(x), sp(y), sp(w));
        let (pad, stride, dil) =
            (conv3(&self.conv.pads, 0), conv3(&self.conv.strides, 1), conv3(&self.conv.dilations, 1));
        let s = |d: usize| if o[d] > 1 { stride[d] } else { 1 };
        let dl = |d: usize| if f[d] > 1 { dil[d] } else { 1 };
        NaiveParams {
            xs: roles(x, cg, false),
            ws: roles(w, kg, true),
            ys: roles(y, kg, false),
            n: x.lens[0] as i32,
            g: g as i32,
            cg: cg as i32,
            kg: kg as i32,
            di: i[0],
            hi: i[1],
            wi: i[2],
            od: o[0],
            oh: o[1],
            ow: o[2],
            fz: f[0],
            fy: f[1],
            fx: f[2],
            sz: s(0),
            sy: s(1),
            sx: s(2),
            dz: dl(0),
            dy: dl(1),
            dx: dl(2),
            pz: pad[0],
            py: pad[1],
            px: pad[2],
            nhwc: nhwc as i32,
            three: three as i32,
        }
    }

    /// Runs MIOpen's direct naive convolutions (`kernels/conv.cu`, `naive_kernel`, with double problems as zlocm's
    /// last resort): `out = alpha * result + beta * out` as `applyalphaBetaUpdate`.
    fn direct(&self, h: &Handle, b: Buffers, alpha: f64, beta: f64) -> R {
        if self.conv.spatial() > 3 {
            return Err(miopenStatusUnsupportedOp);
        }
        let (name, p, f8) = self.naive_kernel(true)?;
        let n = match self.dir {
            Dir::Fwd => p.n as u64 * (p.g * p.kg) as u64 * (p.od * p.oh * p.ow) as u64,
            Dir::BwdData => p.n as u64 * (p.g * p.cg) as u64 * (p.di * p.hi * p.wi) as u64,
            Dir::BwdFilter => (p.g * p.kg * p.cg) as u64 * (p.fz * p.fy * p.fx) as u64,
        };
        // SAFETY: the buffers are the problem's tensors, which the strides address.
        unsafe {
            match f8 {
                Some(t) => {
                    kernels::launch(&CONV, h, name, linear(n), &zlocm_kernels::args![b.x, b.w, b.y, p, alpha, beta, t])
                }
                None => {
                    kernels::launch(&CONV, h, name, linear(n), &zlocm_kernels::args![b.x, b.w, b.y, p, alpha, beta])
                }
            }
        }
    }
}

/// MIOpen's source of the naive solvers' kernel naming and launch.
const SOLVER_CPP: &str = "solver/conv/conv_direct_naive_conv.cpp";

/// `struct NaiveParams` of `kernels/conv.cu`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NaiveParams {
    xs: [u64; 6],
    ws: [u64; 6],
    ys: [u64; 6],
    n: i32,
    g: i32,
    cg: i32,
    kg: i32,
    di: i32,
    hi: i32,
    wi: i32,
    od: i32,
    oh: i32,
    ow: i32,
    fz: i32,
    fy: i32,
    fx: i32,
    sz: i32,
    sy: i32,
    sx: i32,
    dz: i32,
    dy: i32,
    dx: i32,
    pz: i32,
    py: i32,
    px: i32,
    nhwc: i32,
    three: i32,
}

/// `struct F8Types` of `kernels/conv.cu`: the element types of x, w and y, their cast types (-1: none), stochastic
/// rounding and its seed.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct F8Types {
    tx: i32,
    tw: i32,
    ty: i32,
    cx: i32,
    cw: i32,
    cy: i32,
    stoch: i32,
    seed: u32,
}

/// A 1-dimensional problem's tensor as the 2-dimensional one zlocm runs: a unit width after the length, of the
/// length's stride (so packed NCW and NWC tensors are packed NCHW and NHWC ones).
fn unit_width(t: &TensorDesc) -> TensorDesc {
    let mut t = t.clone();
    if t.lens.len() == 3 {
        t.lens.push(1);
        t.strides.push(t.strides[2]);
    }
    t
}

/// `miopen::GetDataType`'s names (`datatype.hpp:39-80`).
fn type_name(t: u32) -> &'static str {
    match t {
        miopenFloat => "float",
        miopenHalf => "half",
        miopenBFloat16 => "bfloat16",
        miopenInt8 => "int8_t",
        miopenInt32 => "int",
        miopenDouble => "double",
        miopenFloat8_fnuz => "float8_fnuz",
        miopenBFloat8_fnuz => "bfloat8_fnuz",
        _ => "int64",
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
