//! The GTC NHWC implicit-GEMM solvers on gfx950 as MIOpen runs them without tuning
//! (`src/solver/conv/conv_asm_implicit_gemm_gtc_{fwd,bwd,wrw}_nhwc.cpp`): `ConvAsmImplicitGemmGTCDynamicFwdXdlopsNHWC`
//! (107), `...BwdXdlopsNHWC` (108) and `...WrwXdlopsNHWC` (110). Each takes its default performance config
//! (`HeuristicInit` over the config list and macro tiles of `gtc_table`), launches that config's kernel
//! (`igemm_*_gtcx35_nhwc_*.s`, on `conv::asm`'s HIP path) with its invoker's arguments and sizes
//! (`src/conv/invokers/impl_gemm_dynamic.cpp` and the backward-weights solver's `GetSolution`), and does what the
//! invoker does around it: the output (or the float buffer half and bfloat16 accumulate in when the GEMM's K is
//! split across workgroups) cleared, NCHW tensors transposed to and from NHWC in the workspace (`BatchedTranspose`,
//! a plain copy here), and the float buffer cast into the output (`CastTensor`).

use super::algo::{Buffers, Dir, Problem};
use super::asm::{Args, Launch};
use super::gtc_table::*;
use super::view::View;
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::{self, UTIL, copy_scaled, linear};
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// A performance config (`PerformanceConfigAsmImplicitGemmGTC`): data type, `nxb`, `nxe`, the macro tile (M, N
/// and K per block), the wave tile, steps and repeats, `multihead`, `vector_store`, the log2 of the GEMM K's
/// global splits, `merge_e`, `tensor_a_pass_through`, and the A and B tensors' thread and cluster lengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cfg {
    pub prec: u32,
    pub nxb: usize,
    pub nxe: usize,
    pub mpb: usize,
    pub npb: usize,
    pub kpb: usize,
    pub wt: [usize; 3],
    pub ws: [usize; 2],
    pub wr: [usize; 2],
    pub mh: usize,
    pub vs: usize,
    pub gks: usize,
    pub me: usize,
    pub pta: usize,
    pub ta_t: [usize; 4],
    pub ta_c: [usize; 4],
    pub tb_t: [usize; 4],
    pub tb_c: [usize; 4],
}

impl Cfg {
    /// The config of a config list's initializer: the type, then `nxb` through `tensor_a_pass_through` in order.
    pub(super) const fn new(
        prec: u32,
        v: [usize; 17],
        ta_t: [usize; 4],
        ta_c: [usize; 4],
        tb_t: [usize; 4],
        tb_c: [usize; 4],
    ) -> Cfg {
        Cfg {
            prec,
            nxb: v[0],
            nxe: v[1],
            mpb: v[2],
            npb: v[3],
            kpb: v[4],
            wt: [v[5], v[6], v[7]],
            ws: [v[8], v[9]],
            wr: [v[10], v[11]],
            mh: v[12],
            vs: v[13],
            gks: v[14],
            me: v[15],
            pta: v[16],
            ta_t,
            ta_c,
            tb_t,
            tb_c,
        }
    }

    /// `BlockSize`: the product of A's cluster lengths.
    fn block(&self) -> usize {
        self.ta_c.iter().product()
    }

    /// `ToKernelName` on gfx950 (`conv_asm_implicit_gemm_gtc_perf_config.cpp`).
    pub fn name(&self, dir: Dir) -> String {
        let d = match dir {
            Dir::Fwd => "fwd",
            Dir::BwdData => "bwd",
            Dir::BwdFilter => "wrw",
        };
        let p = match self.prec {
            miopenFloat => "fp32",
            miopenHalf => "fp16",
            _ => "bf16",
        };
        let x = |v: &[usize]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("x");
        let mut s = format!(
            "igemm_{d}_gtcx35_nhwc_{p}_bx{}_ex{}_bt{}x{}x{}_wt{}_ws{}_wr{}_ta{}_{}_tb{}_{}",
            self.nxb,
            self.nxe,
            self.mpb,
            self.npb,
            self.kpb,
            x(&self.wt),
            x(&self.ws),
            x(&self.wr),
            x(&self.ta_t),
            x(&self.ta_c),
            x(&self.tb_t),
            x(&self.tb_c)
        );
        for (on, tag) in [(self.pta, "_pta"), (self.mh, "_mh"), (self.me, "_me")] {
            if on != 0 {
                s += tag;
            }
        }
        if self.vs != 0 {
            s += &format!("_vs{}", self.vs);
        }
        if self.gks != 0 {
            s += "_gkgs";
        }
        s
    }
}

/// `FWD_MAX_GEMM_K_SPLITS`, `BWD_MAX_GEMM_K_SPLITS`.
const MAX_GKS: usize = 8;

/// `MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_ASM_PK_ATOMIC_ADD_FP16` set to a false value: half splits accumulate in float.
fn no_pk_atomic() -> bool {
    crate::env::disabled("MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_ASM_PK_ATOMIC_ADD_FP16")
}

/// The problem as `ProblemInterpreter` gives it (x's figures as the input's, y's as the output's, whatever the
/// direction), with the adjusted dilations and the assembly kernels' adjusted strides.
struct G {
    dir: Dir,
    prec: u32,
    es: usize,
    g: usize,
    n: usize,
    c: usize,
    k: usize,
    hi: usize,
    wi: usize,
    ho: usize,
    wo: usize,
    y: usize,
    x: usize,
    sh: usize,
    sw: usize,
    ph: usize,
    pw: usize,
    dh: usize,
    dw: usize,
    splits: usize,
}

impl G {
    fn of(v: &View) -> G {
        let [_, hi, wi] = v.i;
        let [_, ho, wo] = v.o;
        let [_, y, x] = v.f;
        let dil = |d: usize| if v.f[d] > 1 { v.dil[d] } else { 1 };
        // `GetAdjustedAsmInputStride*`: with one output row, stride 1 when the filter's reach leaves no right
        // padding to cover.
        let stride = |d: usize, o: usize, i: usize, f: usize| {
            if o > 1 {
                return v.stride[d];
            }
            let tot = (dil(d) * (f - 1)) as i64 - i as i64 + 1;
            if tot - v.pad[d] as i64 >= 0 { 1 } else { v.stride[d] }
        };
        G {
            dir: v.dir,
            prec: v.tx,
            es: v.esize(),
            g: v.groups,
            n: v.n,
            c: v.c,
            k: v.k,
            hi,
            wi,
            ho,
            wo,
            y,
            x,
            sh: stride(1, ho, hi, y),
            sw: stride(2, wo, wi, x),
            ph: v.pad[1],
            pw: v.pad[2],
            dh: dil(1),
            dw: dil(2),
            splits: super::gfx950::split_batch(v),
        }
    }

    fn fp16(&self) -> bool {
        self.prec == miopenHalf
    }

    fn fp32(&self) -> bool {
        self.prec == miopenFloat
    }

    fn unit(&self) -> bool {
        self.x == 1
            && self.y == 1
            && self.sh == 1
            && self.sw == 1
            && self.dh == 1
            && self.dw == 1
            && self.ph == 0
            && self.pw == 0
    }

    fn tiles(
        &self,
        fp32: &'static [(usize, usize, usize)],
        fp16: &'static [(usize, usize, usize)],
        bf16: &'static [(usize, usize, usize)],
    ) -> &'static [(usize, usize, usize)] {
        match self.prec {
            miopenFloat => fp32,
            miopenHalf => fp16,
            _ => bf16,
        }
    }
}

fn gcd(a: usize, b: usize) -> usize {
    let (mut a, mut b) = (a, b);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `magic_div_u32_gen` (`magic_div.hpp`): the magic and shift dividing by `d` as `(mulhi(magic, n) + n) >> shift`.
fn magic(d: usize) -> (u32, u32) {
    let d = d as u64;
    let shift = (0..32).find(|&s| (1u64 << s) >= d).unwrap_or(32);
    let m = ((1u64 << 32) * ((1u64 << shift) - d)) / d + 1;
    (m as u32, shift as u32)
}

/// `magic_div_u32_pack_shift`.
fn pack(s: [u32; 4]) -> u32 {
    s[0] | s[1] << 8 | s[2] << 16 | s[3] << 24
}

/// `ComputeMatrixPadSize`: the elements padding a `col` by `row` matrix to whole blocks adds.
fn pad_size(col: usize, cpb: usize, row: usize, rpb: usize) -> usize {
    let (ce, re) = (col.div_ceil(cpb) * cpb - col, row.div_ceil(rpb) * rpb - row);
    ce * row + re * col + ce * re
}

/// `HeuristicInitMacroTileNoPadGemmK`: the first tile dividing M, N and K; else, among tiles dividing K, the M and N
/// tiles padding least, with the first K tile of those dividing K; (0, 0, 0) when none divides K.
fn macro_tile(m: usize, n: usize, k: usize, tiles: &[(usize, usize, usize)]) -> (usize, usize, usize) {
    if let Some(&t) = tiles.iter().find(|&&(a, b, c)| m.is_multiple_of(a) && n.is_multiple_of(b) && k.is_multiple_of(c))
    {
        return t;
    }
    let (mut min, mut mn) = (usize::MAX, (0, 0));
    for &(a, b, c) in tiles {
        if !k.is_multiple_of(c) {
            continue;
        }
        let pad = pad_size(m, a, k, c) + pad_size(n, b, k, c) + pad_size(m, a, n, b);
        if pad < min {
            (min, mn) = (pad, (a, b));
        }
    }
    tiles.iter().copied().find(|&(a, b, c)| (a, b) == mn && k.is_multiple_of(c)).unwrap_or((0, 0, 0))
}

/// `ComputeLog2GemmKGlobalSplitsWith2DMerge`.
fn log2_splits(grid: usize, max_grid: usize, d0: usize, d1: usize, kpb: usize, max: usize) -> usize {
    let mut r = 0;
    for gs in 0..max {
        if grid << gs > max_grid || !d0.is_multiple_of(1 << gs) || !((d0 >> gs) * d1).is_multiple_of(kpb) {
            break;
        }
        r = gs;
    }
    r
}

/// `igemm_get_max_gks`: the log2 of the largest power of two dividing `k / kpb`, at most `max`.
fn max_gks(k: usize, kpb: usize, max: usize) -> usize {
    if !k.is_multiple_of(kpb) || k == 0 {
        return 0;
    }
    ((k / kpb).trailing_zeros() as usize).min(max)
}

/// The least-padding config of the type whose A and B thread lengths are 1 in dimension 1 (the kernels that pad
/// the GEMM's K), the first of the list when none is (`find_with_gemm_k_pad`).
fn k_pad_pick(list: &[Cfg], g: &G, m: usize, n: usize, k: usize) -> Cfg {
    let mut best = (usize::MAX, 0);
    for (i, c) in list.iter().enumerate() {
        if c.prec != g.prec || !(c.ta_t[1] == 1 && c.tb_t[1] == 1) {
            continue;
        }
        let pad = pad_size(m, c.mpb, k, c.kpb) + pad_size(n, c.npb, k, c.kpb) + pad_size(m, c.mpb, n, c.npb);
        if pad < best.0 {
            best = (pad, i);
        }
    }
    list[best.1]
}

// ----- Forward (conv_asm_implicit_gemm_gtc_fwd_nhwc.cpp) -----

/// `GetImplicitGemmGtcDynamicFwdXdlopsNHWCKernel`: threads per block, blocks, batch splits.
fn fwd_kernel(g: &G, c: &Cfg) -> (usize, usize, usize) {
    let gemm_m = (g.n / g.splits) * g.ho * g.wo;
    let gemm_n = g.k / g.g;
    let grid = g.g * gemm_m.div_ceil(c.mpb) * gemm_n.div_ceil(c.npb) * (1 << c.gks);
    (c.block(), grid, g.splits)
}

/// `PerformanceConfigAsmImplicitGemmGTCFwdXdlopsNHWC::IsValid` (not a spare-set config).
fn fwd_valid(g: &G, c: &Cfg) -> bool {
    if c.prec != g.prec || (no_pk_atomic() && g.fp16() && c.gks != 0 && c.vs != 1) {
        return false;
    }
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let (block, grid, splits) = fwd_kernel(g, c);
    if splits == 0 || block * grid * splits > 0xffff_ffff || (g.fp16() && c.gks != 0 && c.vs != 1 && splits > 1) {
        return false;
    }
    if c.me != 0 {
        let sy = (c.kpb / (g.x * cg)) % g.y;
        let sx = (c.kpb / cg) % g.x;
        let sc = c.kpb % cg;
        if cg >= 0xff_ffff || g.y >= 0xff_ffff || g.x >= 0xff_ffff || sy >= 256 || sx >= 256 || sc >= 256 {
            return false;
        }
    }
    let split = c.gks != 0;
    let shift = usize::from(split);
    if split && c.gks > max_gks(cg, c.kpb, MAX_GKS) {
        return false;
    }
    if !(c.ta_t[1] == 1 && c.tb_t[1] == 1) {
        if cg >> shift == 0 || !cg.is_multiple_of(c.kpb << shift) {
            return false;
        }
        if !g.fp32() {
            let ok = if split {
                kg.is_multiple_of(2)
            } else {
                kg.is_multiple_of(gcd(c.npb, if c.vs == 0 { 8 } else { c.vs }))
            };
            if !ok {
                return false;
            }
        }
    }
    !(c.nxe == 0 && !g.unit())
}

/// `PerformanceConfigAsmImplicitGemmGTCFwdXdlopsNHWC::HeuristicInit`.
fn fwd_heuristic(g: &G) -> Cfg {
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let (gemm_m, gemm_n, gemm_k) = (g.n * g.ho * g.wo, kg, cg * g.y * g.x);
    let no_vector_store = !g.fp32() && !kg.is_multiple_of(2);
    let tile = macro_tile(gemm_m, gemm_n, gemm_k, g.tiles(&FWD_TILES_FP32, &FWD_TILES_FP16, &FWD_TILES_BF16));
    if tile == (0, 0, 0) || no_vector_store {
        return k_pad_pick(&FWD, g, gemm_m, gemm_n, gemm_k);
    }
    for c in FWD.iter().filter(|c| c.prec == g.prec && (c.mpb, c.npb, c.kpb) == tile) {
        let mut need_split = g.fp16() && !g.k.is_multiple_of(8) && g.k.is_multiple_of(2);
        let gks = log2_splits(fwd_kernel(g, c).1, 1200, cg, 1, c.kpb, MAX_GKS);
        need_split |= gks != 0;
        if g.unit() != (c.nxe == 0) || !fwd_valid(g, c) {
            continue;
        }
        let mut r = *c;
        if need_split {
            if no_pk_atomic() && g.fp16() && gks > 0 {
                r.vs = 1;
            }
            if gks > 0 {
                r.gks = gks;
            }
        }
        return r;
    }
    k_pad_pick(&FWD, g, gemm_m, gemm_n, gemm_k)
}

/// The forward kernel's arguments after the three pointers (`MakeImplGemmDynamicForwardXdlopsNHWCInvokerFactory`).
fn fwd_args(g: &G, c: &Cfg, a: &mut Args) {
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let splits = if g.splits == 0 { g.n } else { g.splits };
    let gemm_m = (g.n / splits) * g.ho * g.wo;
    let (mn, mm) = (kg.div_ceil(c.npb), gemm_m.div_ceil(c.mpb));
    let (m0, m1, m2, m3) = (magic(mn), magic(g.ho * g.wo), magic(g.wo), magic(mm * mn));
    let (mut ck, mut yk, mut xk) = (cg as u32, g.y as u32, g.x as u32);
    let (m4, m5, sp1) = if c.me != 0 {
        let (m4, m5) = (magic(g.x * cg), magic(cg));
        let sy = ((c.kpb / (g.x * cg)) % g.y) as u32;
        let sx = ((c.kpb / cg) % g.x) as u32;
        let sc = (c.kpb % cg) as u32;
        yk |= sy << 24;
        xk |= sx << 24;
        ck |= sc << 24;
        (m4, m5, pack([m4.1, m5.1, 0, 0]))
    } else {
        (magic(1), magic(1), 0)
    };
    let i = |v: usize| v as i32;
    a.i32(i(g.hi)).i32(i(g.wi)).i32(i(g.n / splits)).i32(i(kg)).i32(ck as i32).i32(i(g.ho)).i32(i(g.wo));
    a.i32(i(g.sh)).i32(i(g.sw)).i32(i(g.dh)).i32(i(g.dw)).i32(i(g.ph)).i32(i(g.pw)).i32(yk as i32).i32(xk as i32);
    a.i32(i(g.g));
    for m in [m0, m1, m2, m3, m4, m5] {
        a.u32(m.0);
    }
    a.u32(pack([m0.1, m1.1, m2.1, m3.1])).u32(sp1).i32(c.gks as i32).u32(0);
}

// ----- Backward data (conv_asm_implicit_gemm_gtc_bwd_nhwc.cpp) -----

/// The backward GEMMs' tiling of dx: filter phases (`y_tilda`, `x_tilda`), the tilde extents, their left ends and
/// slices.
struct Tilda {
    yt: usize,
    xt: usize,
    ht: usize,
    wt: usize,
    hl: usize,
    wl: usize,
    hs: usize,
    ws: usize,
}

fn tilda(g: &G) -> Tilda {
    let (yt, xt) = (g.sh / gcd(g.sh, g.dh), g.sw / gcd(g.sw, g.dw));
    let ht = g.ho + (g.dh * (g.y - 1)).div_ceil(g.sh);
    let wt = g.wo + (g.dw * (g.x - 1)).div_ceil(g.sw);
    let hl = (g.ph as i64 - (g.dh * (yt - 1)) as i64).max(0) as usize / g.sh;
    let wl = (g.pw as i64 - (g.dw * (xt - 1)) as i64).max(0) as usize / g.sw;
    let hr = ht.min((g.ph + g.hi - 1).div_ceil(g.sh) + 1);
    let wr = wt.min((g.pw + g.wi - 1).div_ceil(g.sw) + 1);
    Tilda { yt, xt, ht, wt, hl, wl, hs: hr.saturating_sub(hl), ws: wr.saturating_sub(wl) }
}

/// `GetImplicitGemmGtcDynamicBwdXdlopsNHWCKernel`.
fn bwd_kernel(g: &G, c: &Cfg) -> (usize, usize, usize) {
    let t = tilda(g);
    let gemm_m = (g.n / g.splits) * t.hs * t.ws;
    let gemm_n = g.c / g.g;
    let mut grid = g.g * gemm_m.div_ceil(c.mpb) * gemm_n.div_ceil(c.npb) * (1 << c.gks);
    if c.mh != 0 {
        grid *= t.yt * t.xt;
    }
    (c.block(), grid, g.splits)
}

/// `PerformanceConfigAsmImplicitGemmGTCBwdXdlopsNHWC::IsValid` (not a spare-set config).
fn bwd_valid(g: &G, c: &Cfg) -> bool {
    if c.prec != g.prec || (no_pk_atomic() && g.fp16() && c.gks != 0 && c.vs != 1) {
        return false;
    }
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let (block, grid, splits) = bwd_kernel(g, c);
    if splits == 0 || (g.fp16() && c.gks != 0 && c.vs != 1 && splits > 1) || block * grid * splits > 0xffff_ffff {
        return false;
    }
    let split = c.gks != 0;
    if split {
        let max = if c.me == 1 {
            let padded = kg.div_ceil(c.kpb);
            if padded == 0 { 0 } else { (padded.ilog2() as usize).min(MAX_GKS) }
        } else {
            max_gks(kg, c.kpb, MAX_GKS)
        };
        if c.gks > max {
            return false;
        }
    }
    if !cg.is_multiple_of(gcd(c.tb_t[3], 4 * (4 / g.es))) {
        return false;
    }
    if c.ta_t[1] != 1 {
        let shift = usize::from(split);
        if kg >> shift == 0 || !kg.is_multiple_of(c.kpb << shift) {
            return false;
        }
    }
    if c.nxe == 0 && !g.unit() {
        return false;
    }
    if !g.fp32() && !(c.ta_t[1] == 1 && c.tb_t[3] == 1 && c.me == 1 && !split) {
        let ok =
            if split { cg.is_multiple_of(2) } else { cg.is_multiple_of(gcd(c.npb, if c.vs == 0 { 8 } else { c.vs })) };
        if !ok {
            return false;
        }
    }
    true
}

/// `PerformanceConfigAsmImplicitGemmGTCBwdXdlopsNHWC::HeuristicInit`.
fn bwd_heuristic(g: &G) -> Cfg {
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let t = tilda(g);
    let (gemm_m, gemm_n, gemm_k) = (g.n * t.hs * t.ws, cg, kg);
    let no_vector_store = !g.fp32() && !cg.is_multiple_of(2);
    let tile = macro_tile(gemm_m, gemm_n, gemm_k, g.tiles(&BWD_TILES_FP32, &BWD_TILES_FP16, &BWD_TILES_BF16));
    if tile == (0, 0, 0) || no_vector_store {
        return k_pad_pick(&BWD, g, gemm_m, gemm_n, gemm_k);
    }
    for c in BWD.iter().filter(|c| c.prec == g.prec && (c.mpb, c.npb, c.kpb) == tile) {
        let mut need_split = g.fp16() && !g.c.is_multiple_of(8) && g.c.is_multiple_of(2);
        let gks = log2_splits(bwd_kernel(g, c).1, 1200, kg, 1, c.kpb, MAX_GKS);
        need_split |= gks != 0;
        if g.unit() != (c.nxe == 0) || !bwd_valid(g, c) {
            continue;
        }
        let mut r = *c;
        if need_split {
            if no_pk_atomic() && g.fp16() && gks > 0 {
                r.vs = 1;
            }
            if gks > 0 {
                r.gks = gks;
            }
        }
        return r;
    }
    k_pad_pick(&BWD, g, gemm_m, gemm_n, gemm_k)
}

/// The backward-data kernel's arguments after the three pointers
/// (`MakeImplGemmDynamicBackwardDataXdlopsNHWCInvokerFactory`).
fn bwd_args(g: &G, c: &Cfg, a: &mut Args) {
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let t = tilda(g);
    let gemms = t.xt * t.yt;
    let n1 = g.n.checked_div(g.splits).unwrap_or(1);
    let gemm_m = n1 * t.hs * t.ws;
    let (mn, mm) = (cg.div_ceil(c.npb), gemm_m.div_ceil(c.mpb));
    let (mx, my, mg) = (magic(t.xt), magic(t.yt), magic(g.g * mn * mm));
    let (m0, m1) = (magic(mn), magic(mn * mm));
    let m2 = magic(if c.nxe != 0 { t.ws } else { g.wi });
    let m3 = magic(t.hs * t.ws);
    let many = gemms > 1;
    let pick = |m: u32, v: usize| if many { m as i32 } else { v as i32 };
    let i = |v: usize| v as i32;
    a.i32(i(g.hi)).i32(i(g.wi)).i32(i(n1)).i32(i(kg)).i32(i(cg)).i32(i(g.ho)).i32(i(g.wo));
    a.i32(i(g.sh)).i32(i(g.sw)).i32(i(g.dh)).i32(i(g.dw)).i32(i(g.ph)).i32(i(g.pw)).i32(i(g.y)).i32(i(g.x));
    a.i32(pick(mx.0, 0)).i32(pick(mx.1, 0));
    a.i32(i(g.dh / gcd(g.sh, g.dh))).i32(i(g.dw / gcd(g.sw, g.dw))).i32(i(t.yt)).i32(i(t.xt));
    a.i32(pick(mg.0, t.ht)).i32(pick(mg.1, t.wt)).i32(pick(my.0, g.y)).i32(pick(my.1, g.x));
    a.i32(i(t.hs)).i32(i(t.ws)).i32(i(t.hl)).i32(i(t.wl)).i32(i(g.g));
    for m in [m0, m1, m2, m3] {
        a.u32(m.0);
    }
    a.u32(pack([m0.1, m1.1, m2.1, m3.1])).i32(c.gks as i32);
}

// ----- Backward weights (conv_asm_implicit_gemm_gtc_wrw_nhwc.cpp) -----

/// `PerformanceConfigAsmImplicitGemmGTCWrwXdlopsNHWC::ComputeKernelOccupancy`.
fn wrw_occupancy(c: &Cfg) -> usize {
    let size = if c.prec == miopenFloat { 4 } else { 2 };
    let acc = c.mpb * c.npb / c.block();
    let (lds_a, lds_b) = (size * c.mpb * c.kpb, size * c.npb * c.kpb);
    let lds_single = if lds_a >= lds_b { lds_a * 2 } else { lds_b * 2 };
    let (lds, vgprs, accs) = (64 * 1024, 256, 256);
    let aux = if c.nxe == 0 { 36 } else { 42 };
    let a_per = if size == 2 && c.ta_t[3] > 1 { 2 } else { 1 };
    let b_per = if size == 2 && c.tb_t[3] > 1 { 2 } else { 1 };
    // bfloat16 counts as one byte per element here, as in the source.
    let per_element = if c.prec == miopenHalf { 2 } else { 1 };
    let (ta, tb) = (c.ta_t[1] * c.ta_t[3], c.tb_t[1] * c.tb_t[3]);
    let vgpr = ta / a_per + tb / b_per + ta / per_element + tb / per_element + aux;
    let lds_usage = if size == 2 {
        if lds_single >= lds / 2
            || (lds_single <= lds / 4 && lds_single > lds / 8 && acc < accs / 2 && vgpr < vgprs / 3)
        {
            lds_single
        } else {
            lds_single * 2
        }
    } else {
        lds_single
    };
    (lds / lds_usage).min((accs / acc).min(vgprs / vgpr))
}

/// `GetImplicitGemmGtcDynamicWrwXdlopsNHWCKernel`: threads per block, blocks, occupancy.
fn wrw_kernel(g: &G, c: &Cfg) -> (usize, usize, usize) {
    let cg = g.c / g.g;
    let c_padded = cg.div_ceil(c.tb_t[3]) * c.tb_t[3];
    let gemm_n = (c_padded * g.y * g.x).div_ceil(c.npb) * c.npb;
    let grid = g.g * (g.k / g.g).div_ceil(c.mpb) * gemm_n.div_ceil(c.npb);
    (c.block(), grid, wrw_occupancy(c))
}

/// `PerformanceConfigAsmImplicitGemmGTCWrwXdlopsNHWC::IsValid` (not a spare-set config).
fn wrw_valid(g: &G, c: &Cfg) -> bool {
    if c.prec != g.prec || (no_pk_atomic() && g.fp16() && c.tb_t[3] != 1 && c.gks != 0 && c.vs != 1) {
        return false;
    }
    let (block, grid, occupancy) = wrw_kernel(g, c);
    if block * grid * occupancy > 0xffff_ffff || occupancy == 0 || (c.nxe == 0 && !g.unit()) {
        return false;
    }
    g.fp32() || ((g.c / g.g).is_multiple_of(c.tb_t[3]) && (g.k / g.g).is_multiple_of(c.ta_t[3]))
}

/// `SetParamsForKSplit`.
fn wrw_split(g: &G, c: &mut Cfg, occupancy: usize) {
    if (g.fp16() && (c.tb_t[3] == 1 || no_pk_atomic())) || (g.prec == miopenBFloat16 && c.tb_t[3] == 1) {
        c.vs = 1;
    }
    c.gks = occupancy;
}

/// `PerformanceConfigAsmImplicitGemmGTCWrwXdlopsNHWC::HeuristicInit` on a device of `cus` compute units.
fn wrw_heuristic(g: &G, cus: usize) -> Cfg {
    let (cg, kg) = (g.c / g.g, g.k / g.g);
    let (mut gemm_n, gemm_m) = (cg * g.y * g.x, kg);
    let no_vector_store = !g.fp32() && !cg.is_multiple_of(2);
    let tile = macro_tile(gemm_m, gemm_n, 0, g.tiles(&WRW_TILES_FP32, &WRW_TILES_FP16, &WRW_TILES_BF16));
    let finish = |c: &Cfg| {
        let (_, grid, occupancy) = wrw_kernel(g, c);
        let need = grid <= 600 || cus * occupancy / grid != 0;
        let mut r = *c;
        if need {
            wrw_split(g, &mut r, occupancy);
        }
        r
    };
    let mut k_pad = || {
        let mut best = (usize::MAX, 0);
        for (i, c) in WRW.iter().enumerate() {
            if c.prec != g.prec {
                continue;
            }
            if !g.fp32() && (!cg.is_multiple_of(c.tb_t[3]) || !kg.is_multiple_of(c.ta_t[3])) {
                continue;
            }
            if g.fp32() {
                let c_padded = cg.div_ceil(c.tb_t[3]) * c.tb_t[3];
                gemm_n = (c_padded * g.y * g.x).div_ceil(c.npb) * c.npb;
            }
            let pad = pad_size(gemm_m, c.mpb, 0, c.kpb)
                + pad_size(gemm_n, c.npb, 0, c.kpb)
                + pad_size(gemm_m, c.mpb, gemm_n, c.npb);
            if pad < best.0 {
                best = (pad, i);
            }
        }
        finish(&WRW[best.1])
    };
    if tile == (0, 0, 0) || no_vector_store {
        return k_pad();
    }
    for c in WRW.iter().filter(|c| c.prec == g.prec && (c.mpb, c.npb, c.kpb) == tile) {
        if g.unit() != (c.nxe == 0) || !wrw_valid(g, c) {
            continue;
        }
        return finish(c);
    }
    k_pad()
}

// ----- The solvers' runs -----

/// A solver's run on a problem: the GTC kernel's launch (pointers unset), which tensors (x, w, y) go through
/// NHWC copies in the workspace, the workspace offsets of those copies and of the float buffer, whether the kernel
/// accumulates in that buffer, and whether its cast clamps (forward).
pub struct Plan {
    pub launch: Launch,
    trans: [bool; 3],
    offsets: [usize; 4],
    cast: bool,
    clamp: bool,
}

thread_local! {
    /// The config the thread's runs take instead of the default one (`force`).
    static FORCED: std::cell::Cell<Option<(Dir, Cfg)>> = const { std::cell::Cell::new(None) };
}

/// The config list of a direction.
pub fn configs(dir: Dir) -> &'static [Cfg] {
    match dir {
        Dir::Fwd => &FWD,
        Dir::BwdData => &BWD,
        Dir::BwdFilter => &WRW,
    }
}

/// Makes the calling thread's runs of direction `dir`'s solver take config `c` (as a perf-db entry would make
/// MIOpen's) instead of `HeuristicInit`'s; `None` restores the default.
pub fn force(dir: Dir, c: Option<Cfg>) {
    FORCED.set(c.map(|c| (dir, c)));
}

/// `IsValid` of config `c` on the problem `v`.
pub fn valid(v: &View, c: &Cfg) -> bool {
    let g = G::of(v);
    g.splits != 0
        && match g.dir {
            Dir::Fwd => fwd_valid(&g, c),
            Dir::BwdData => bwd_valid(&g, c),
            Dir::BwdFilter => wrw_valid(&g, c),
        }
}

/// Solver 107, 108 or 110's run on the problem `v` (the direction's solver; applicability is
/// `gfx950::applicable_one`'s) on a device of `cus` compute units; `None` when the archive lacks its kernel.
pub fn plan(v: &View, cus: usize) -> Option<Plan> {
    let g = G::of(v);
    if g.splits == 0 {
        return None;
    }
    let forced = FORCED.get().filter(|f| f.0 == g.dir).map(|f| f.1);
    let mut a = Args::default();
    for _ in 0..3 {
        a.u64(0);
    }
    let (cfg, global, cast) = match g.dir {
        Dir::Fwd => {
            let c = forced.unwrap_or_else(|| fwd_heuristic(&g));
            let (block, grid, splits) = fwd_kernel(&g, &c);
            fwd_args(&g, &c, &mut a);
            let cast = if g.fp16() { c.vs == 1 && c.gks > 0 } else { g.prec == miopenBFloat16 && c.gks > 0 };
            (c, [grid * block, splits, 1], cast)
        }
        Dir::BwdData => {
            let c = forced.unwrap_or_else(|| bwd_heuristic(&g));
            let (block, grid, splits) = bwd_kernel(&g, &c);
            bwd_args(&g, &c, &mut a);
            let cast = if g.fp16() { c.vs == 1 && c.gks > 0 } else { g.prec == miopenBFloat16 && c.gks > 0 };
            (c, [grid * block, splits, 1], cast)
        }
        Dir::BwdFilter => {
            let c = forced.unwrap_or_else(|| wrw_heuristic(&g, cus));
            let (block, grid, _) = wrw_kernel(&g, &c);
            // `GetSolution`: the splits from the occupancy and the device, then trimmed to those with work.
            let mut gkgs = (if c.gks >= 1 { cus * c.gks / grid } else { 1 }).max(1);
            let min_n = if c.nxe == 1 { c.ta_t[1] } else { 1 };
            let nb = if c.nxe == 1 { c.ta_c[1] } else { c.kpb };
            let gemm_k = (g.n / g.splits).div_ceil(min_n) * g.ho * g.wo;
            let per_wg = gemm_k.div_ceil(gkgs).div_ceil(nb) * nb;
            gkgs = gemm_k.div_ceil(per_wg);
            let i = |v: usize| v as i32;
            a.i32(i(g.hi)).i32(i(g.wi)).i32(i(g.n / g.splits)).i32(i(g.k / g.g)).i32(i(g.c / g.g));
            a.i32(i(g.ho)).i32(i(g.wo)).i32(i(g.sh)).i32(i(g.sw)).i32(i(g.dh)).i32(i(g.dw)).i32(i(g.ph));
            a.i32(i(g.pw)).i32(i(g.y)).i32(i(g.x)).i32(i(gkgs)).i32(i(g.g)).i32(i(per_wg));
            let cast = c.gks >= 1 && (g.prec == miopenBFloat16 || (g.fp16() && (c.tb_t[3] == 1 || c.vs == 1)));
            (c, [grid * block, g.splits, gkgs], cast)
        }
    };
    let name = cfg.name(g.dir);
    super::asm::object(&format!("{name}.s"))?;
    // The transposes (`TransposeSolutionDefault2Nhwc` / `Nhwc2Default`), trivial with a dimension of 1.
    let lens = tensor_lens(&g);
    let trans = lens.map(|l| v.nchw() && l[1] != 1 && l[2] * l[3] != 1);
    let mut sizes = [0; 4];
    for r in 0..3 {
        if trans[r] {
            sizes[r] = lens[r].iter().product::<usize>() * g.es;
        }
    }
    let out = out_role(g.dir);
    if cast {
        sizes[3] = 4 * lens[out].iter().product::<usize>();
    }
    let mut offsets = [0; 4];
    for r in 1..4 {
        offsets[r] = offsets[r - 1] + sizes[r - 1].next_multiple_of(256);
    }
    let launch = Launch {
        file: format!("{name}.s"),
        name,
        global: global.map(|x| x as u32),
        local: [cfg.block() as u32, 1, 1],
        args: a,
    };
    Some(Plan { launch, trans, offsets, cast, clamp: g.dir == Dir::Fwd })
}

/// The NCHW lengths of x, w (as K, C per group, Y, X) and y.
fn tensor_lens(g: &G) -> [[usize; 4]; 3] {
    [[g.n, g.c, g.hi, g.wi], [g.k, g.c / g.g, g.y, g.x], [g.n, g.k, g.ho, g.wo]]
}

/// The tensor (0 x, 1 w, 2 y) the direction writes.
fn out_role(dir: Dir) -> usize {
    match dir {
        Dir::Fwd => 2,
        Dir::BwdData => 0,
        Dir::BwdFilter => 1,
    }
}

/// Runs the plan on the problem's buffers: the invoker of `GetSolution`.
pub fn run(h: &mut Handle, p: &Problem, b: &Buffers, plan: Plan) -> R {
    let v = View::of(p);
    let g = G::of(&v);
    let lens = tensor_lens(&g);
    let out = out_role(g.dir);
    let ptrs = [b.x, b.w, b.y];
    let ws = |r: usize| b.ws + plan.offsets[r] as u64;
    let elems = |r: usize| lens[r].iter().product::<usize>();
    let need = plan.offsets[3] + if plan.cast { 4 * elems(out) } else { 0 };
    if need > 0 && (b.ws == 0 || b.ws_size < need) {
        return Err(miopenStatusBadParm);
    }
    // The tensor the kernel reads or writes for role r: the NHWC copy when there is one.
    let side = |r: usize| if plan.trans[r] { ws(r) } else { ptrs[r] };
    let nchw = |r: usize| TensorDesc {
        dtype: g.prec,
        lens: lens[r].to_vec(),
        strides: strides(lens[r], false),
        layout: None,
        vector: 1,
        cast: None,
    };
    let nhwc = |r: usize| TensorDesc { strides: strides(lens[r], true), ..nchw(r) };
    let dst = if plan.cast { ws(3) } else { side(out) };
    h.zero(dst, if plan.cast { 4 } else { g.es } * elems(out))?;
    for r in (0..3).filter(|&r| r != out && plan.trans[r]) {
        copy_scaled(h, &nchw(r), ptrs[r], &nhwc(r), ws(r), 1.0, 0.0)?;
    }
    let mut l = plan.launch;
    for (r, at) in [(0, 0), (1, 8), (2, 16)] {
        let ptr = if r == out { dst } else { side(r) };
        l.args.0[at..at + 8].copy_from_slice(&ptr.to_le_bytes());
    }
    super::asm::launch(h, &l)?;
    if plan.cast {
        let n = elems(out) as i64;
        let (src, to) = (ws(3), side(out));
        let shape = linear(n as u64);
        if g.prec == miopenHalf {
            let clamp = i32::from(plan.clamp);
            let args = zlocm_kernels::args![src, to, n, clamp];
            // SAFETY: n floats in the workspace's float buffer and n halves of the output (or its NHWC copy).
            unsafe { kernels::launch(&UTIL, h, "cast_f32_f16", shape, &args) }?;
        } else {
            let args = zlocm_kernels::args![src, to, n];
            // SAFETY: n floats in the workspace's float buffer and n bfloat16s of the output (or its NHWC copy).
            unsafe { kernels::launch(&UTIL, h, "cast_f32_bf16", shape, &args) }?;
        }
    }
    if plan.trans[out] {
        copy_scaled(h, &nhwc(out), ws(out), &nchw(out), ptrs[out], 1.0, 0.0)?;
    }
    Ok(())
}

/// Packed strides of NCHW lengths, NCHW or NHWC.
fn strides(l: [usize; 4], nhwc: bool) -> Vec<usize> {
    let [_, c, h, w] = l;
    if nhwc { vec![h * w * c, 1, w * c, c] } else { vec![c * h * w, h * w, w, 1] }
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-dnn/conv/gtc.rs"]
mod tests;
