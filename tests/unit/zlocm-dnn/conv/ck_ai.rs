//! `conv::ck_ai`: libstdc++'s `std::sort` order (against g++ 13's output for the same input), and the instances
//! KernelTuningNet and candidate selection pick with MIOpen's model files (`tests/data/miopen/`).

use super::*;
use crate::conv::view::{Layout, View};

fn dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/miopen")
}

/// `std::sort` of (index, score) pairs by decreasing score, scores `(s >> 16) % 7` of the linear congruential
/// sequence `s = s * 1103515245 + 12345` from 12345 (the last case all equal), as g++ 13 orders them.
const SORTED: [&str; 7] = [
    "2 3 4 0 1",
    "2 4 11 5 6 3 8 9 1 12 15 0 14 7 10 13",
    "16 14 13 10 7 11 15 8 6 9 4 3 5 12 2 0 1",
    "24 12 37 0 29 26 22 15 3 6 38 7 4 18 27 11 34 16 2 20 30 23 28 25 9 21 35 10 32 33 39 13 8 5 1 31 19 17 14 36",
    "1 24 44 45 20 55 38 68 10 6 5 88 71 28 91 39 51 46 81 2 41 36 43 37 35 54 57 59 63 89 77 17 19 9 11 13 15 12 53 64 18 67 96 22 70 72 7 30 85 32 74 75 66 90 78 80 82 62 83 25 92 16 52 40 33 97 23 29 42 3 26 4 0 34 84 31 87 76 14 69 98 95 94 93 61 60 99 86 79 73 65 58 56 50 49 48 47 27 21 8",
    "45 25 26 191 266 35 264 38 258 92 253 200 268 202 211 219 220 241 240 233 226 62 229 184 163 171 286 285 162 279 108 138 178 151 154 298 21 22 122 124 69 120 71 72 66 78 127 80 205 204 116 87 196 112 175 93 95 64 96 181 98 190 101 102 143 287 249 50 135 37 14 33 53 6 29 5 271 232 230 252 275 177 17 277 106 27 186 227 284 174 173 0 288 130 293 294 295 157 156 4 139 269 225 237 242 146 246 74 147 214 212 247 210 82 83 47 46 43 89 255 91 256 192 31 142 149 141 150 153 155 164 167 188 216 244 250 272 273 278 297 299 23 55 115 113 117 110 67 68 36 34 32 140 75 76 3 94 195 238 137 235 228 194 217 81 213 224 99 221 218 276 1 7 8 9 291 10 15 281 16 56 274 270 257 42 251 48 248 51 54 114 104 131 169 170 119 148 179 160 109 172 189 159 187 111 121 236 58 165 12 239 13 283 59 282 166 231 49 118 254 18 40 39 19 260 261 262 263 265 28 296 185 209 208 61 145 84 85 203 207 201 88 199 2 103 193 100 97 77 183 65 176 215 133 180 70 290 223 289 128 136 20 11 126 125 134 132 144 292 152 280 129 234 90 197 198 86 206 79 182 105 73 222 107 63 60 24 57 243 168 245 52 44 161 41 259 158 267 30 123",
    "38 26 27 28 29 30 31 32 33 34 35 36 37 25 39 40 41 42 43 44 45 46 47 48 49 13 1 2 3 4 5 6 7 8 9 10 11 12 0 14 15 16 17 18 19 20 21 22 23 24",
];

#[test]
fn sort_orders_ties_as_libstdcxx() {
    let mut s: u32 = 12345;
    for (case, want) in [5usize, 16, 17, 40, 100, 300, 50].into_iter().zip(SORTED) {
        let mut v: Vec<(usize, f32)> = (0..case)
            .map(|i| {
                s = s.wrapping_mul(1103515245).wrapping_add(12345);
                (i, if want == SORTED[6] { 1.0 } else { ((s >> 16) % 7) as f32 })
            })
            .collect();
        stl_sort(&mut v, &|a: &(usize, f32), b: &(usize, f32)| a.1 > b.1);
        let got: Vec<String> = v.iter().map(|p| p.0.to_string()).collect();
        assert_eq!(got.join(" "), want, "{case} elements");
    }
}

#[test]
fn heap_sort_sorts() {
    let mut v: Vec<u32> = (0..200u32).map(|i| (i * 7919) % 211).collect();
    heap_sort(&mut v, &|a: &u32, b: &u32| a < b);
    assert!(v.windows(2).all(|w| w[0] <= w[1]));
}

#[allow(clippy::too_many_arguments)]
fn view(
    dir: Dir,
    ty: u32,
    n: usize,
    c: usize,
    k: usize,
    g: usize,
    i: [usize; 3],
    f: [usize; 3],
    pad: usize,
    stride: usize,
) -> View {
    let o = [0, 1, 2].map(|a| (i[a] + 2 * if f[a] > 1 { pad } else { 0 } - f[a]) / stride + 1);
    let spatial = if i[0] == 1 && f[0] == 1 { 2 } else { 3 };
    View {
        dir,
        spatial,
        tx: ty,
        tw: ty,
        ty,
        n,
        c,
        k,
        groups: g,
        i,
        o,
        f,
        pad: [0, 1, 2].map(|a| if f[a] > 1 { pad } else { 0 }),
        stride: [stride; 3],
        dil: [1; 3],
        lx: Layout::ChannelsLast,
        lw: Layout::ChannelsLast,
        ly: Layout::ChannelsLast,
        packed: true,
        cast: false,
    }
}

fn heuristics(dir: &std::path::Path, ai: bool, idx_override: u64) -> Heuristics<'_> {
    Heuristics { dir, device: "gfx950", ai, idx_override }
}

/// Solver `id`'s pick on `v`: the type string and split-K.
fn pick(h: &Heuristics, id: u64, v: &View, ab: AlphaBeta) -> Option<(&'static str, usize)> {
    h.choose(id, v, ab).map(|c| (g::inst(c.inst).id, c.kb))
}

fn first(v: &View, ab: AlphaBeta) -> Option<(&'static str, usize)> {
    g::valid(&Ck::of(v), ab).first().map(|&i| (g::inst(i).id, 1))
}

fn grouped_id(d: Dir, nd: usize) -> u64 {
    match (d, nd) {
        (Dir::Fwd, 2) => 137,
        (Dir::BwdData, 2) => 155,
        (Dir::BwdFilter, 2) => 156,
        (Dir::Fwd, _) => 138,
        (Dir::BwdData, _) => 141,
        _ => 140,
    }
}

/// With the models off (`MIOPEN_DEBUG_*_AI_HEUR=0`), or without their files, each solver takes the first valid
/// instance with split-K 1.
#[test]
fn without_models_the_first_valid_instance() {
    use zlocm_dnn_sys::miopenDataType_t::*;
    let d = dir();
    let none = std::path::Path::new("/nonexistent");
    for dirn in [Dir::Fwd, Dir::BwdData, Dir::BwdFilter] {
        for nd in [2, 3] {
            for ty in [miopenFloat, miopenHalf, miopenBFloat16] {
                let (i, f) = if nd == 2 { ([1, 9, 9], [1, 3, 3]) } else { ([3, 9, 9], [3, 3, 3]) };
                let v = view(dirn, ty, 2, 8, 16, 1, i, f, 1, 1);
                let id = grouped_id(dirn, nd);
                let want = first(&v, AlphaBeta::Default);
                assert!(want.is_some());
                assert_eq!(pick(&heuristics(&d, false, 0), id, &v, AlphaBeta::Default), want, "{id} {ty}");
                assert_eq!(pick(&heuristics(none, true, 0), id, &v, AlphaBeta::Default), want, "{id} {ty}");
            }
        }
    }
}

/// A problem (direction, type, spatial dimensions, figures) and the pick: type string and split-K.
type Pin = (Dir, u32, usize, [usize; 8], &'static str, usize);

/// The instances and split-K the models pick, through MIOpen's files on gfx950.
#[test]
fn model_picks() {
    use zlocm_dnn_sys::miopenDataType_t::*;
    let d = dir();
    let h = heuristics(&d, true, 0);
    // Direction, type, spatial dimensions, [N, C, K, groups, H = W (depth 3), filter (depth at most 3), pad,
    // stride], the pick and its split-K. Among them: 16 x 16 MFMA and V3 instances; split-K up to 128; two-stage
    // backward weights; the last but one has 1x1 backward-weights candidates of the explicit GEMM, whose name the
    // model's metadata does not map (`EncodeKernelParams` throws), so it takes the first valid instance; the last
    // takes the forward solver's fixed choice for half (more than 8 channels, one group, fewer than 64 outputs).
    #[rustfmt::skip]
    let cases: [Pin; 13] = [
        (Dir::Fwd, miopenHalf, 2, [2, 64, 64, 1, 14, 3, 1, 1], "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<128, 16, 32, 64, OddC, 16, 16, 1, 1, 8, 8, 4, 1, 1, BlkGemmPipelineScheduler: Interwave, BlkGemmPipelineVersion: v1>", 1),
        (Dir::Fwd, miopenFloat, 2, [4, 16, 32, 1, 7, 1, 0, 1], "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<128, 32, 16, 64, OddC, 16, 16, 1, 1, 4, 4, 2, 1, 1, BlkGemmPipelineScheduler: Interwave, BlkGemmPipelineVersion: v1>", 1),
        (Dir::Fwd, miopenBFloat16, 2, [16, 32, 32, 32, 8, 3, 1, 1], "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle<64, 64, 16, 16, Default, 16, 16, 4, 1, 4, 1, 1, 1, 1, 8>", 1),
        (Dir::BwdData, miopenHalf, 2, [2, 64, 64, 1, 14, 3, 1, 1], "DeviceGroupedConvBwdDataMultipleD_Xdl_CShuffle_v1<256, 128, 64, 32, 8, 8, Default, 32, 32, 2, 1, 8, 8, 1, 1>", 1),
        (Dir::BwdFilter, miopenFloat, 2, [2, 8, 8, 1, 8, 1, 0, 1], "DeviceGroupedConvBwdWeight_Xdl_CShuffle<64, 32, 64, 4, Default, 4, 1, 2, 1, 2, 4, 4, 1, 1, 4>", 8),
        (Dir::BwdFilter, miopenHalf, 2, [2, 6, 10, 2, 7, 3, 1, 2], "DeviceGroupedConvBwdWeightTwoStage_Xdl_CShuffle<64, 16, 16, 32, Default, 8, 1, 1, 1, 4, 1, 4, 1, 1, 1, BlkGemmPipelineScheduler: Intrawave, BlkGemmPipelineVersion: v1, 1>", 8),
        (Dir::BwdFilter, miopenHalf, 2, [16, 32, 32, 32, 8, 3, 1, 1], "DeviceGroupedConvBwdWeightTwoStage_Xdl_CShuffle<64, 16, 16, 32, Default, 8, 1, 1, 1, 4, 1, 4, 1, 1, 1, BlkGemmPipelineScheduler: Intrawave, BlkGemmPipelineVersion: v1, 1>", 32),
        (Dir::Fwd, miopenFloat, 3, [2, 64, 64, 1, 14, 3, 1, 1], "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<128, 16, 32, 64, Default, 16, 16, 1, 1, 4, 4, 4, 1, 1, BlkGemmPipelineScheduler: Interwave, BlkGemmPipelineVersion: v1>", 1),
        (Dir::BwdData, miopenHalf, 3, [4, 16, 32, 1, 7, 1, 0, 1], "DeviceGroupedConvBwdDataMultipleD_Xdl_CShuffle_v1<256, 64, 16, 64, 16, 16, Default, 16, 16, 1, 1, 16, 8, 1, 1>", 1),
        (Dir::BwdFilter, miopenFloat, 3, [8, 3, 16, 1, 16, 3, 1, 1], "DeviceGroupedConvBwdWeight_Xdl_CShuffle<128, 128, 32, 4, Default, 4, 2, 1, 4, 4, 1, 1, 1, 1, 1>", 128),
        (Dir::BwdFilter, miopenBFloat16, 3, [8, 3, 16, 1, 16, 3, 1, 1], "DeviceGroupedConvBwdWeightTwoStage_Xdl_CShuffle<256, 64, 64, 64, Default, 8, 1, 1, 4, 8, 1, 8, 1, 1, 1, BlkGemmPipelineScheduler: Intrawave, BlkGemmPipelineVersion: v1, 1>", 128),
        (Dir::BwdFilter, miopenHalf, 3, [2, 8, 8, 1, 8, 1, 0, 1], "DeviceGroupedConvBwdWeight_Xdl_CShuffle<64, 64, 64, 4, Default, 8, 2, 2, 2, 4, 2, 4, 1, 1, 2>", 1),
        (Dir::Fwd, miopenHalf, 3, [2, 16, 32, 1, 8, 3, 1, 1], "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<64, 16, 16, 128, Default, 16, 16, 1, 1, 8, 8, 4, 1, 1, BlkGemmPipelineScheduler: Interwave, BlkGemmPipelineVersion: v1>", 1),
    ];
    for (dirn, ty, nd, [n, c, k, g, hw, f, pad, st], want, kb) in cases {
        let (i, ff) = if nd == 2 { ([1, hw, hw], [1, f, f]) } else { ([3, hw, hw], [f.min(3), f, f]) };
        let v = view(dirn, ty, n, c, k, g, i, ff, pad, st);
        let id = grouped_id(dirn, nd);
        assert_eq!(pick(&h, id, &v, AlphaBeta::Default), Some((want, kb)), "{id} {ty} {:?}", (n, c, k, g, hw, f));
    }
}

/// `MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS_IDX_OVERRIDE`: a valid kernel's index for half and bfloat16,
/// before the fixed choices; past the valid kernels, or for float, ignored.
#[test]
fn forward_3d_index_override() {
    use zlocm_dnn_sys::miopenDataType_t::*;
    let d = dir();
    let v = view(Dir::Fwd, miopenHalf, 2, 16, 32, 1, [3, 8, 8], [3, 3, 3], 1, 1);
    let valid = g::valid(&Ck::of(&v), AlphaBeta::Default);
    assert_eq!(pick(&heuristics(&d, true, 3), 138, &v, AlphaBeta::Default), Some((g::inst(valid[3]).id, 1)));
    let past = valid.len() as u64;
    assert_eq!(
        pick(&heuristics(&d, true, past), 138, &v, AlphaBeta::Default),
        pick(&heuristics(&d, true, 0), 138, &v, AlphaBeta::Default)
    );
    let v = view(Dir::Fwd, miopenFloat, 2, 16, 32, 1, [3, 8, 8], [3, 3, 3], 1, 1);
    assert_eq!(
        pick(&heuristics(&d, true, 3), 138, &v, AlphaBeta::Default),
        pick(&heuristics(&d, true, 0), 138, &v, AlphaBeta::Default)
    );
}
