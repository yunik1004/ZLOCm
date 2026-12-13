//! The grouped composable-kernel solvers' instances on gfx950 (forward 137 / 138, backward data 155 / 141, backward
//! weights 156 / 140): each factory's instances in `GetInstances` order ([`super::ck_table`]), each device
//! operation's `IsSupportedArgument` and `GetWorkSpaceSize` on the NHWGC problem MIOpen's `CKArgs` builds
//! (`conv_hip_implicit_gemm_grouped_*.cpp`, `conv_hip_implicit_gemm_3d_grouped_*.cpp`; NCHW problems run on
//! transposed copies), `FillValidKernelsIDs`, and what an instance's kernel computes ([`Plan`]).

use super::algo::Dir;
use super::ck_table::{INSTS, LISTS};
use super::view::View;

/// A device operation of the grouped lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle` (`gridwise_gemm_multiple_abd_xdl_cshuffle`, pipeline v1).
    FwdAbd,
    /// `DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3` (`gridwise_gemm_xdl_cshuffle_conv_v3`).
    FwdV3,
    /// The same with `DirectLoad` (gfx950 only).
    FwdV3Direct,
    /// `DeviceGroupedConvFwdMultipleD_Xdl_CShuffle_Large_Tensor` (the ABD GEMM per split of N).
    FwdLarge,
    /// `DeviceGroupedConvBwdDataMultipleD_Xdl_CShuffle_v1` (one GEMM per filter phase).
    BwdV1,
    /// `DeviceGroupedConvBwdWeight_Xdl_CShuffle` (`gridwise_gemm_xdlops_bwd_weight`, atomic adds onto the zeroed
    /// weights).
    WrwXdl,
    /// `DeviceGroupedConvBwdWeight_Xdl_CShuffleV3` (atomic adds onto the zeroed weights with split-K, else stores).
    WrwV3,
    /// `DeviceGroupedConvBwdWeightMultipleD_Xdl_CShuffle` (a float workspace, then the alpha-beta operation).
    WrwMultiD,
    /// `DeviceGroupedConvBwdWeightTwoStage_Xdl_CShuffle` (a float workspace, then the conversion).
    WrwTwoStage,
    /// `DeviceGroupedConvBwdWeight_Explicit_Xdl` over `DeviceBatchedGemmMultiD_Xdl_CShuffle_V3` (1x1 filters).
    WrwExplicit,
}

/// MIOpen's `miopenAlphaBetaCase_t` and the 3-dimensional solvers' factory for each; and the fusion solvers'
/// factories, by their output operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaBeta {
    Default,
    Scale,
    Bilinear,
    /// `AddClamp` with the bias as a D tensor (`ConvCKIgemmGrpFwdBiasActivFused`).
    BiasClamp,
    /// `Clamp` (`ConvCKIgemmGrpFwdActivFused`).
    Clamp,
    /// `ScaleAddScaleAddRelu` with the residual and the bias as D tensors (`ConvCKIgemmFwdBiasResAddActivFused`).
    ScaleAddRelu,
}

impl AlphaBeta {
    /// `GetAlphaBetaCase`: `None` for alpha 0 with beta non-zero (`ERROR_STATE`).
    pub fn of(alpha: f64, beta: f64) -> Option<Self> {
        match (alpha == 1.0, beta == 0.0) {
            (true, true) => Some(Self::Default),
            (false, true) => Some(Self::Scale),
            _ if alpha != 0.0 => Some(Self::Bilinear),
            _ => None,
        }
    }
}

/// An instance: its device operation, `GetTypeString`, and template parameters. `k` is the device operation's K
/// per block as its type string names it (the Xdl and multiple-D backward-weights operations' `K0PerBlock` counts
/// K1-vectors, the others' elements); `gs` a `GemmSpecialization` (backward data: M and N padded as `DoPadGemmM` and
/// `DoPadGemmN` say); `spec` a convolution specialization (0 default, 1 1x1 pad 0, 2 1x1 stride 1 pad 0, 3 odd C,
/// 4 3x3).
#[derive(Clone, Copy, Debug)]
pub struct Inst {
    pub kind: Kind,
    pub id: &'static str,
    pub m: usize,
    pub n: usize,
    pub k: usize,
    pub ak1: usize,
    pub bk1: usize,
    pub xdl: usize,
    pub spec: usize,
    pub gs: usize,
    pub avd: usize,
    pub asv: usize,
    pub bvd: usize,
    pub bsv: usize,
    pub csv: usize,
    pub ngm: usize,
    pub ver: usize,
    /// The blockwise pipeline's prefetch stages (`PrefetchStages`).
    pub pf: usize,
}

impl Inst {
    /// Fields in the generated table's order: block, M, N, K per block, AK1, BK1, MPerXDL, NPerXDL, M and N XDL per
    /// wave, specialization, GEMM specialization, A's source vector dimension and width, B's, C's store width,
    /// groups merged, scheduler (1 interwave), pipeline version, A's and B's LDS widths, C-shuffle M and N, prefetch
    /// stages.
    pub const fn new(kind: Kind, id: &'static str, p: [usize; 25]) -> Self {
        Inst {
            kind,
            id,
            m: p[1],
            n: p[2],
            k: p[3],
            ak1: p[4],
            bk1: p[5],
            xdl: p[6],
            spec: p[10],
            gs: p[11],
            avd: p[12],
            asv: p[13],
            bvd: p[14],
            bsv: p[15],
            csv: p[16],
            ngm: p[17],
            ver: p[19],
            pf: p[24],
        }
    }

    /// K per block in elements.
    pub fn kpb(&self) -> usize {
        match self.kind {
            Kind::WrwXdl | Kind::WrwMultiD => self.k * self.ak1,
            _ => self.k,
        }
    }

    /// Whether the GEMM specialization pads M, N or K (`GemmSpecialization` order: Default, M, N, K, MN, MK, NK,
    /// MNK).
    fn pads(&self, axis: char) -> bool {
        let g = self.gs;
        match axis {
            'm' => matches!(g, 1 | 4 | 5 | 7),
            'n' => matches!(g, 2 | 4 | 6 | 7),
            _ => matches!(g, 3 | 5 | 6 | 7),
        }
    }
}

/// The problem as `CKArgs` gives it to CK: groups, batch, channels and outputs per group, spatial lengths
/// (`[d, h, w]`, a 2-dimensional problem's depth 1), left and adjusted right pads, adjusted strides and dilations
/// (`problem_description_interpreter.hpp`: stride 1 where the output length is 1, dilation 1 where the filter's is,
/// the right pad what the last window needs past the input), the data type and the spatial dimensions.
#[derive(Clone, Debug)]
pub struct Ck {
    pub dir: Dir,
    pub nd: usize,
    pub ty: u32,
    pub g: usize,
    pub n: usize,
    pub c: usize,
    pub k: usize,
    pub i: [usize; 3],
    pub o: [usize; 3],
    pub f: [usize; 3],
    pub pl: [usize; 3],
    pub pr: [usize; 3],
    pub s: [usize; 3],
    pub d: [usize; 3],
}

impl Ck {
    pub fn of(v: &View) -> Self {
        let mut s = v.stride;
        let mut d = v.dil;
        let mut pr = [0; 3];
        for a in 0..3 {
            if v.o[a] <= 1 {
                s[a] = 1;
            }
            if v.f[a] <= 1 {
                d[a] = 1;
            }
            let need = 1 + (v.f[a] - 1) * d[a] + (v.o[a].max(1) - 1) * s[a];
            pr[a] = need.saturating_sub(v.pad[a] + v.i[a]);
        }
        Ck {
            dir: v.dir,
            nd: v.spatial,
            ty: v.tx,
            g: v.groups,
            n: v.n,
            c: v.cg(),
            k: v.kg(),
            i: v.i,
            o: v.o,
            f: v.f,
            pl: v.pad,
            pr,
            s,
            d,
        }
    }

    /// The spatial axes CK sees.
    fn axes(&self) -> std::ops::Range<usize> {
        3 - self.nd..3
    }

    fn esize(&self) -> usize {
        crate::tensor::type_size(self.ty)
    }

    fn osp(&self) -> usize {
        self.o.iter().product()
    }

    fn isp(&self) -> usize {
        self.i.iter().product()
    }

    fn fsp(&self) -> usize {
        self.f.iter().product()
    }

    /// The convolution specialization's checks (`IsSupportedArgument`).
    fn spec_ok(&self, spec: usize) -> bool {
        let one = |a: usize| self.f[a] == 1 && self.pl[a] == 0 && self.pr[a] == 0;
        match spec {
            1 => self.axes().all(one),
            2 => self.axes().all(|a| one(a) && self.s[a] == 1),
            4 => self.c == 1 && self.axes().all(|a| self.f[a] == 3),
            _ => true,
        }
    }

    /// Each tensor's bytes under 2 GiB (`CheckValidity`, `AreDescriptorsSmallerThan2GB`).
    fn under_2gb(&self) -> bool {
        let es = self.esize();
        let lim = 1usize << 31;
        self.n * self.g * self.c * self.isp() * es <= lim
            && self.g * self.k * self.c * self.fsp() * es <= lim
            && self.n * self.g * self.k * self.osp() * es <= lim
    }

    /// The backward-data GEMMs, one per filter phase that has taps (`TransformConvBwdDataToGemm_v1`): M
    /// (images by the phase's output slice) and K before padding (the phase's taps by output channels).
    fn bwd_gemms(&self) -> Vec<(usize, usize)> {
        let mut per_axis = Vec::new();
        for a in 0..3 {
            let (s, d, f, p) = (self.s[a], self.d[a], self.f[a], self.pl[a]);
            let tilde = s / gcd(s, d);
            let full = self.o[a] + (d * (f - 1)).div_ceil(s);
            let begin = p.saturating_sub(d * (tilde - 1)) / s;
            let end = full.min((p + self.i[a] - 1).div_ceil(s) + 1);
            per_axis.push((tilde, end.saturating_sub(begin), f));
        }
        let mut out = Vec::new();
        for iz in 0..per_axis[0].0 {
            for iy in 0..per_axis[1].0 {
                for ix in 0..per_axis[2].0 {
                    let dots: Vec<usize> = [iz, iy, ix]
                        .iter()
                        .zip(&per_axis)
                        .map(|(&i, &(t, _, f))| f.saturating_sub(i).div_ceil(t))
                        .collect();
                    let taps: usize = dots.iter().product();
                    if taps == 0 {
                        continue;
                    }
                    let m = self.n * per_axis.iter().map(|x| x.1).product::<usize>();
                    out.push((m, taps * self.k));
                }
            }
        }
        out
    }

    /// `IsSupportedArgument` of `inst` with split-K `kb` (the factories' workspace set, as `CKArgs::IsSupportedBy`
    /// sets it whenever `GetWorkSpaceSize` is not 0).
    pub fn supports(&self, inst: &Inst, kb: usize) -> bool {
        if kb == 0 || !self.spec_ok(inst.spec) {
            return false;
        }
        let (c, k, g) = (self.c, self.k, self.g);
        let kpb = inst.kpb();
        match inst.kind {
            Kind::FwdAbd | Kind::FwdLarge => {
                let ngm = inst.ngm;
                if ngm > 1 && !(c == 1 && g.is_multiple_of(ngm)) {
                    return false;
                }
                let a = (inst.avd == 2 && c.is_multiple_of(inst.asv))
                    || (inst.kind == Kind::FwdAbd
                        && inst.avd == 1
                        && (c == 1 || ngm == 1)
                        && g.is_multiple_of(inst.asv));
                let (gm, gn, gk) = (self.n * self.osp() * ngm, k * ngm, self.fsp() * c);
                a && inst.bvd == 2
                    && c.is_multiple_of(inst.bsv)
                    && k.is_multiple_of(inst.csv)
                    && (inst.pads('m') || gm.is_multiple_of(inst.m))
                    && (inst.pads('n') || gn.is_multiple_of(inst.n))
                    && (inst.pads('k') || gk.is_multiple_of(kpb))
                    && (inst.kind == Kind::FwdLarge || self.under_2gb())
            }
            Kind::FwdV3 | Kind::FwdV3Direct => {
                let gk = self.fsp() * c;
                let kp = if inst.pads('k') { gk.div_ceil(kpb) * kpb } else { gk };
                let np = if inst.pads('n') { k.div_ceil(inst.n) * inst.n } else { k };
                inst.avd == 2
                    && c.is_multiple_of(inst.asv)
                    && inst.bvd == 2
                    && c.is_multiple_of(inst.bsv)
                    && k.is_multiple_of(inst.csv)
                    && self.under_2gb()
                    && (inst.pads('k') || gk.is_multiple_of(kpb))
                    && kp.is_multiple_of(inst.asv)
                    && kp.is_multiple_of(inst.bsv)
                    && np.is_multiple_of(inst.csv)
                    && (inst.ver == 1 || kp.div_ceil(kpb) > inst.pf)
            }
            Kind::BwdV1 => {
                let (pm, pn) = (inst.pads('m'), inst.pads('n'));
                inst.avd == 2
                    && k.is_multiple_of(inst.asv)
                    && inst.bvd == 1
                    && c.is_multiple_of(inst.bsv)
                    && c.is_multiple_of(inst.csv)
                    && self.under_2gb()
                    && (pn || c.is_multiple_of(inst.n))
                    && self.bwd_gemms().iter().all(|&(m, _)| pm || m.is_multiple_of(inst.m))
            }
            Kind::WrwXdl => {
                inst.avd == 2
                    && inst.bvd == 2
                    && k.is_multiple_of(inst.asv)
                    && c.is_multiple_of(inst.bsv)
                    && c.is_multiple_of(inst.csv)
                    && self.under_2gb()
            }
            Kind::WrwMultiD => {
                // `WorkspaceInOutScalarPerVector`: C's width, at most 4 for the float workspace.
                inst.avd == 2
                    && inst.bvd == 2
                    && k.is_multiple_of(inst.asv)
                    && c.is_multiple_of(inst.bsv)
                    && c.is_multiple_of(inst.csv)
                    && c.is_multiple_of(inst.csv.min(4))
                    && self.under_2gb()
            }
            Kind::WrwV3 => {
                let loops = (self.n * self.osp()).div_ceil(kb * kpb);
                (inst.ver == 1 || loops > inst.pf)
                    && inst.avd == 1
                    && inst.bvd == 1
                    && k.is_multiple_of(inst.asv)
                    && c.is_multiple_of(inst.bsv)
                    && c.is_multiple_of(inst.csv)
                    && self.under_2gb()
            }
            Kind::WrwTwoStage => {
                let loops = (self.n * self.osp()).div_ceil(kb * kpb);
                if !(inst.ver == 1 || loops > inst.pf) {
                    return false;
                }
                let ngm = inst.ngm;
                if ngm > 1
                    && !(k * ngm <= inst.m
                        && self.fsp() * c * ngm <= inst.n
                        && c == 1
                        && k == 1
                        && g.is_multiple_of(ngm))
                {
                    return false;
                }
                let w = 2;
                let xc = g == 1 && (c * self.f[w]).is_multiple_of(inst.bsv) && self.pl[w] == 0 && self.pr[w] == 0;
                let vec = (c.is_multiple_of(inst.bsv) || xc) && k.is_multiple_of(inst.asv);
                // Without vector access, only merged single-channel groups (G strides of 1) load.
                (vec || (k == 1 && c == 1 && ngm > 1))
                    && self.under_2gb()
                    && inst.avd == 1
                    && inst.bvd == 1
                    && c.is_multiple_of(inst.csv)
            }
            Kind::WrwExplicit => {
                if !self.axes().all(|a| self.f[a] == 1 && self.s[a] == 1 && self.pl[a] == 0 && self.pr[a] == 0) {
                    return false;
                }
                let (m, n, gk) = (k, c, self.n * self.osp());
                let kpad = inst.pads('k');
                let read_vec = lcm(inst.ak1, inst.bk1);
                let k_ok = if kpad {
                    let read = gk.div_ceil(kb * read_vec) * read_vec;
                    read * (kb - 1) < gk
                } else {
                    gk.is_multiple_of(kb * kpb)
                };
                (kpad || (gk.is_multiple_of(inst.ak1) && gk.is_multiple_of(inst.bk1)))
                    && (inst.pads('m') || m.is_multiple_of(inst.m))
                    && (inst.pads('n') || n.is_multiple_of(inst.n))
                    && k_ok
                    && m.is_multiple_of(inst.asv)
                    && n.is_multiple_of(inst.bsv)
                    && n.is_multiple_of(inst.csv)
                    && (inst.ver == 1 || gk.div_ceil(kb * kpb) > inst.pf)
            }
        }
    }

    /// `GetWorkSpaceSize` of `inst` (NHWGC needs no transposes): the two-stage operation's float result of the
    /// merged groups (`GetWorkspaceETensorSizeBytes`, in 128 bytes), the multiple-D operation's float workspace, the
    /// explicit GEMM's float result when it converts in a second stage (`IsTwoStageNeeded`: 2-byte weights stored
    /// an odd number at a time).
    pub fn workspace(&self, inst: &Inst) -> usize {
        let filter = self.k * self.c * self.fsp();
        match inst.kind {
            Kind::WrwTwoStage => (4 * inst.ngm * filter * self.g).div_ceil(128) * 128,
            Kind::WrwMultiD => 4 * filter * self.g,
            Kind::WrwExplicit if !self.esize().is_multiple_of(4) && !inst.csv.is_multiple_of(2) => 4 * filter * self.g,
            _ => 0,
        }
    }
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn lcm(a: usize, b: usize) -> usize {
    a / gcd(a, b) * b
}

/// The factory of a problem's direction, spatial dimensions, data type and alpha-beta case: its instances as
/// [`INSTS`] indices (empty for a factory CK has none for).
pub fn list(dir: Dir, nd: usize, ty: u32, ab: AlphaBeta) -> &'static [u16] {
    LISTS.iter().find(|l| l.0 == dir && l.1 == nd && l.2 == ty && l.3 == ab).map_or(&[], |l| l.4)
}

pub fn inst(i: u16) -> &'static Inst {
    &INSTS[i as usize]
}

/// `FillValidKernelsIDs`: the factory's instances that support the problem with split-K 1, as [`INSTS`] indices in
/// factory order.
/// The bias the bias-and-clamp factory passes as a D tensor has strides other than the output's, which the large
/// tensor operation refuses.
pub fn valid(p: &Ck, ab: AlphaBeta) -> Vec<u16> {
    let d_ok = |i: &Inst| !(ab == AlphaBeta::BiasClamp && i.kind == Kind::FwdLarge);
    list(p.dir, p.nd, p.ty, ab).iter().copied().filter(|&i| d_ok(inst(i)) && p.supports(inst(i), 1)).collect()
}

/// The instance a CK fusion solver selects on the forward problem `v` (`HeuristicInit`: `valid_kernels[0]`, the
/// first of factory `ab` supporting it) and what it computes; `None` when none does. The residual-add factory is
/// 3-dimensional only: a 2-dimensional problem is the 3-dimensional one of depth 1 (MIOpen's `CKArgs` copies its 4
/// strides into the 6 of the 3-dimensional problem, shifted and the last left unset,
/// `conv_ck_igemm_fwd_bias_res_add_activ_fused.cpp:97-107`).
pub fn fused(v: &View, ab: AlphaBeta) -> Option<(u16, Plan)> {
    let mut c = Ck::of(v);
    if ab == AlphaBeta::ScaleAddRelu {
        c.nd = 3;
    }
    let first = *valid(&c, ab).first()?;
    Some((first, plan(&c, inst(first), 1)))
}

/// `FindConvPtrByID`: the factory's first instance with type string `id`.
pub fn by_id(p: &Ck, ab: AlphaBeta, id: &str) -> Option<u16> {
    list(p.dir, p.nd, p.ty, ab).iter().copied().find(|&i| inst(i).id == id)
}

/// Where instance `i` (an [`INSTS`] index) first stands in the factory for the problem: the factory's [`LISTS`]
/// index and the instance's position in it.
pub fn place(p: &Ck, ab: AlphaBeta, i: u16) -> Option<(usize, usize)> {
    let f = LISTS.iter().position(|l| l.0 == p.dir && l.1 == p.nd && l.2 == p.ty && l.3 == ab)?;
    Some((f, LISTS[f].4.iter().position(|&j| j == i)?))
}

/// `GetCKSplitkMaxWorkspaceSize`: the most workspace an instance supporting the problem needs (the solvers' loop
/// evaluates the split-K CK deduces alone; a pipeline-v2/v5 instance repeats a pipeline-v1 tile of the same
/// workspace and acceptance but for the prefetch check, which the v1 one passes).
pub fn max_workspace(p: &Ck, ab: AlphaBeta) -> usize {
    list(p.dir, p.nd, p.ty, ab)
        .iter()
        .map(|&i| inst(i))
        .filter(|i| p.supports(&Inst { ver: 1, ..**i }, 1))
        .map(|i| p.workspace(i))
        .max()
        .unwrap_or(0)
}

/// How an instance's kernel sums each output element: the blockwise XDL order ([`super::ck::CkOrder`]); the K
/// batches (split-K `kb`, each `chunk` of the GEMM's K but the last, `last` long, each padded to whole blocks);
/// how the batches combine and the result is stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub order: super::ck::CkOrder,
    pub kb: usize,
    pub chunk: usize,
    pub last: usize,
    pub store: Store,
}

/// How an instance's partial sums reach the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    /// The sum converted once and stored (forward, backward data; one-stage backward weights without split-K).
    Set,
    /// Each batch's sum converted and added atomically in the data type onto the zeroed output.
    AtomicOnZero,
    /// Each batch's sum added atomically in float onto a zeroed float workspace, converted once (two-stage) or
    /// through the alpha-beta operation (multiple-D).
    FloatWorkspace,
}

/// What instance `inst` computes on the problem with split-K `kb`. Backward weights split K = images by output
/// pixels into `kb` batches: one-stage and two-stage operations into equal batches of whole blocks
/// (`TransformConvBwdWeightToGemm{,V2}`: K0 = ceil(K / (K1 · K0PerBlock · kb)) · K0PerBlock per batch), the explicit
/// GEMM into `KRead` lengths (`ceil(K / (kb · lcm(AK1, BK1))) · lcm(AK1, BK1)`, the last batch the rest,
/// `SplitKBatchOffset`).
pub fn plan(p: &Ck, inst: &Inst, kb: usize) -> Plan {
    let kpb = inst.kpb();
    let pack = match inst.kind {
        Kind::WrwXdl | Kind::WrwMultiD => inst.ak1,
        _ => lcm(inst.ak1, inst.bk1),
    };
    let order = super::ck::xdl_order(p.ty, inst.xdl, kpb, pack);
    let gk = p.n * p.osp();
    let (chunk, last) = match inst.kind {
        Kind::WrwXdl | Kind::WrwMultiD | Kind::WrwV3 | Kind::WrwTwoStage => {
            let c = gk.div_ceil(kpb * kb) * kpb;
            (c, c)
        }
        Kind::WrwExplicit => {
            let v = lcm(inst.ak1, inst.bk1);
            let read = gk.div_ceil(kb * v) * v;
            (read, gk - read * (kb - 1))
        }
        _ => (0, 0),
    };
    let two_stage_explicit =
        inst.kind == Kind::WrwExplicit && !p.esize().is_multiple_of(4) && !inst.csv.is_multiple_of(2);
    let store = match inst.kind {
        Kind::WrwXdl => Store::AtomicOnZero,
        Kind::WrwV3 | Kind::WrwExplicit if two_stage_explicit && kb == 1 => Store::Set,
        Kind::WrwExplicit if two_stage_explicit => Store::FloatWorkspace,
        Kind::WrwV3 | Kind::WrwExplicit if kb > 1 => Store::AtomicOnZero,
        Kind::WrwMultiD => Store::FloatWorkspace,
        Kind::WrwTwoStage if kb > 1 => Store::FloatWorkspace,
        _ => Store::Set,
    };
    Plan { order, kb, chunk, last, store }
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-dnn/conv/ck_grouped.rs"]
mod tests;
