//! The Winograd RxS solvers on gfx950 as MIOpen runs them (`src/solver/conv/conv_winoRxS.cpp`): `ConvBinWinoRxS<3,2>`
//! (37), `ConvBinWinoRxS<2,3>` (53) and `ConvBinWinogradRxSf2x3g1` (84, `<2,3>`'s solution with its default
//! performance config), each one launch of the V30 shader (`Conv_Winograd_v30_3_1_*.s`, gfx94x code, on
//! `conv::asm`'s HIP path) with `GetSolution`'s kernel arguments and sizes; and the fused
//! `ConvBinWinogradRxSf2x3g1Fused` (131) on the same shader with a bias and a leaky RELU.

use super::algo::{Buffers, Dir, Problem};
use super::asm::{Args, Launch};
use super::view::View;
use crate::entry::R;
use crate::handle::Handle;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// `MAX_CU_LIMIT`: the most workgroup groups a performance config names.
const MAX_CU_LIMIT: usize = 512;

/// `GetBestNGroupParam` (`conv_winoRxS.cpp:119-190`): the number of workgroup groups that minimizes the shader's
/// granulated MAC count per group, with a penalty growing with the count.
#[allow(clippy::too_many_arguments)]
pub fn best_n_groups(
    r: usize,
    s: usize,
    r_stride: usize,
    s_stride: usize,
    c: usize,
    k: usize,
    oh: usize,
    ow: usize,
    pad_h: usize,
    pad_w: usize,
    n: usize,
    idil_w: usize,
    idil_h: usize,
    n_groups: usize,
    g: usize,
    o_tile: usize,
    f_tile: usize,
) -> usize {
    let round = |v: usize, m: usize| v.div_ceil(m) * m;
    let mut r_factor = f_tile * 2;
    let mut s_factor = r_factor;
    let mut c_factor = 2;
    let (k_factor, nwh_factor) = (32, 32);
    let w_factor = o_tile * idil_w * s_stride;
    let h_factor = o_tile * idil_h * r_stride;
    if s_stride == 1 && idil_w == 1 && s <= f_tile {
        s_factor = f_tile;
    }
    if (r_stride == 1 && idil_h == 1) || r % (f_tile * 2) == 1 {
        r_factor = f_tile;
    }
    if s_stride == 2 || r_stride == 2 || idil_w == 2 || idil_h == 2 {
        c_factor = 1;
    }
    let (g_s, g_r, g_c, g_k) = (round(s, s_factor), round(r, r_factor), round(c, c_factor), round(k, k_factor));
    let (mut g_w, mut g_h) = (ow, oh);
    if pad_w.is_multiple_of(2) && (idil_w > 1 || s_stride > 1) {
        g_w += 1;
    }
    if pad_h % 2 == 1 && (idil_h > 1 || r_stride > 1) {
        g_h += 1;
    }
    let g_w = round(g_w, w_factor);
    let g_h = round(g_h, h_factor);
    let g_n_w_h = round(g_w * g_h * n, nwh_factor * w_factor * h_factor);
    let mut best = 1;
    let mut min = 0f64;
    for i in 1..n_groups {
        let g_n_w_h_k = round(g_n_w_h * g_k, nwh_factor * w_factor * h_factor * k_factor * i);
        let macs = g_n_w_h_k * g_c * g_s * g_r;
        let per_cu = (i * g).div_ceil(n_groups);
        let mut metric = per_cu as f64 * macs as f64 / i as f64;
        if macs as f64 / i as f64 > 1.0e7 {
            metric *= 1.0 + i as f64 * 0.003;
        } else {
            metric *= 1.0 + i as f64 * 0.04;
        }
        if i == 1 {
            min = metric;
        }
        if min > metric {
            best = i;
            min = metric;
        }
    }
    best
}

/// `PerformanceConfigConvBinWinogradRxS::HeuristicInit<data, filter>` (`:331-385`) on a device of `cus` compute
/// units (`GetMaxHardwareComputeUnits`).
fn default_n_groups(v: &View, f2x3: bool, cus: usize) -> usize {
    if v.groups == 1 {
        return cus;
    }
    let (wdata, wfilter) = if f2x3 { (2, 3) } else { (3, 2) };
    // MIOpen's `in` is x forward and y backward (`ProblemDescription`'s roles); `out` the other.
    let (ini, inc, outi, outc) = if v.dir == Dir::Fwd { (v.i, v.c, v.o, v.k) } else { (v.o, v.k, v.i, v.c) };
    let (in_g, out_g) = (inc / v.groups, outc / v.groups);
    let [_, fh, fw] = v.f;
    if v.dir == Dir::BwdFilter {
        best_n_groups(
            ini[1],
            ini[2],
            v.dil[1],
            v.dil[2],
            v.n,
            in_g,
            fh,
            fw,
            v.pad[2],
            v.pad[1],
            out_g,
            v.stride[1],
            v.stride[2],
            cus,
            v.groups,
            wdata,
            wfilter,
        )
    } else {
        best_n_groups(
            fh,
            fw,
            v.stride[1],
            v.stride[2],
            in_g,
            out_g,
            outi[1],
            outi[2],
            v.pad[2],
            v.pad[1],
            v.n,
            v.dil[1],
            v.dil[2],
            cus,
            v.groups,
            wdata,
            wfilter,
        )
    }
}

/// `GetPerfConfFromEnv`: `MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3_PERF_VALS` or `..._F3X2_PERF_VALS`, a group count in
/// 1..=512 and at most the device's compute units, else none.
fn n_groups_from_env(f2x3: bool, cus: usize) -> Option<usize> {
    let name = if f2x3 {
        "MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3_PERF_VALS"
    } else {
        "MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F3X2_PERF_VALS"
    };
    let s = crate::env::string(name).filter(|s| !s.is_empty())?;
    let n: usize = s.trim().parse().ok()?;
    ((1..=MAX_CU_LIMIT).contains(&n) && n <= cus).then_some(n)
}

/// Element strides of a buffer of `nk` x `c` x `h` x `w` x `g` in the dimension order `order` (innermost first,
/// `FillLayoutStride`): `[nk, c, h, w, g]`.
fn strides(order: &[char], nk: usize, c: usize, h: usize, w: usize, g: usize) -> [u32; 5] {
    let mut s = [0u32; 5];
    let mut cum = 1usize;
    for d in order {
        let (i, len) = match d {
            'N' => (0, nk),
            'C' => (1, c),
            'H' => (2, h),
            'W' => (3, w),
            _ => (4, g),
        };
        s[i] = cum as u32;
        cum *= len;
    }
    s
}

/// The launch of solver `id` (37, 53 or 84) on the problem, on a device of `cus` compute units, its tensor
/// pointers left 0 for `bind`.
pub fn launch(id: u64, v: &View, cus: usize) -> Launch {
    let f2x3 = id != 37;
    let n_groups = default_n_groups(v, f2x3, cus);
    // The environment's performance config sets the grid; the kernel argument stays the solution's.
    let grid_groups = n_groups_from_env(f2x3, cus).unwrap_or(n_groups);
    let fp32 = v.all(miopenFloat);
    let stride_w = v.stride[2];
    let postfix = format!(
        "{}{}",
        if f2x3 { "_f2x3" } else { "_f3x2" },
        if stride_w == 1 {
            "_stride1"
        } else if v.dir != Dir::BwdData {
            "_stride2"
        } else {
            "_dilation2"
        }
    );
    let name = format!("miopenSp3AsmConv_v30_3_1_gfx9_{}{postfix}", if fp32 { "fp32" } else { "fp16_dot2_edc" });
    let file = format!("Conv_Winograd_v30_3_1_{}{postfix}.s", if fp32 { "fp32" } else { "fp16_dot2" });
    const F_REVERSE_R: i32 = 1;
    const F_REVERSE_S: i32 = 2;
    const F_FLIP_K_C: i32 = 4;
    const F_NKC_STRIDES: i32 = 1 << 9;
    const F_GROUP_STRIDES: i32 = 1 << 10;
    const F_USE_ACTIVATION_MODE: i32 = 1 << 14;
    let mut flags = F_NKC_STRIDES | F_GROUP_STRIDES | F_USE_ACTIVATION_MODE;
    let g = v.groups;
    let [_, fh, fw] = v.f;
    // GetCompiledInParameters (`compiled_in_parameters.hpp`) in MIOpen's roles; the data, filter and output buffer
    // layouts (`GetGroupConvLayout`, `GetSwappedNCLayout`).
    let (n, c, h, w, k, oh, ow, r, s, pad_h, pad_w, d_order, o_order, f_order): (
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        &[char],
        &[char],
        &[char],
    );
    if v.dir != Dir::BwdFilter {
        let fwd = v.dir == Dir::Fwd;
        let (ini, inc, outi, outc) = if fwd { (v.i, v.c, v.o, v.k) } else { (v.o, v.k, v.i, v.c) };
        (n, c, h, w, k, oh, ow, r, s) = (v.n, inc / g, ini[1], ini[2], outc / g, outi[1], outi[2], fh, fw);
        (pad_h, pad_w) = if fwd {
            (v.pad[1] as i64, v.pad[2] as i64)
        } else {
            (fh as i64 - v.pad[1] as i64 - 1, fw as i64 - v.pad[2] as i64 - 1)
        };
        // NGCHW data and output; GNCHW filter forward, GCNHW backward.
        d_order = &['W', 'H', 'C', 'G', 'N'];
        o_order = &['W', 'H', 'C', 'G', 'N'];
        f_order = if fwd { &['W', 'H', 'C', 'N', 'G'] } else { &['W', 'H', 'N', 'C', 'G'] };
        if !fwd {
            flags |= F_REVERSE_R | F_REVERSE_S | F_FLIP_K_C;
        }
    } else {
        // In = dy, out = x: C is the batch, K dy's channels, R x S dy's image, N x's channels, H x W x's image, the
        // output's image the filter's.
        (c, k, r, s, n, h, w, oh, ow) = (v.n, v.k / g, v.o[1], v.o[2], v.c / g, v.i[1], v.i[2], fh, fw);
        (pad_h, pad_w) = (v.pad[1] as i64, v.pad[2] as i64);
        // CGNHW data, GCNHW output, CGNHW filter.
        d_order = &['W', 'H', 'N', 'G', 'C'];
        o_order = &['W', 'H', 'N', 'C', 'G'];
        f_order = &['W', 'H', 'N', 'G', 'C'];
    }
    let d = strides(d_order, n, c, h, w, g);
    let o = strides(o_order, n, k, oh, ow, g);
    let f = strides(f_order, k, c, r, s, g);
    let mut a = Args::default();
    a.i32(n as i32).i32(c as i32).i32(h as i32).i32(w as i32).i32(k as i32);
    a.i32(n_groups as i32).i32(flags).i32(0);
    // data, filter, out (`bind`), return address.
    a.u64(0).u64(0).u64(0).u64(0);
    a.i32(r as i32).i32(s as i32).i32(pad_h as i32).i32(pad_w as i32).i32(oh as i32).i32(ow as i32);
    // bias address, alpha, beta, the four offsets.
    a.u64(0).i32(0).i32(0).u64(0).u64(0).u64(0).u64(0);
    for t in [d, f, o] {
        a.u32(t[0]).u32(t[1]).u32(t[2]).u32(t[3]);
    }
    a.i32(g as i32).u32(d[4]).u32(f[4]).u32(o[4]);
    // Identity activation.
    a.u8(0);
    Launch { file, name, global: [(512 * grid_groups * g) as u32, 1, 1], local: [512, 1, 1], args: a }
}

/// The offsets of the data, filter and output pointers in the arguments.
const DATA: usize = 32;
const FILTER: usize = 40;
const OUT: usize = 48;

/// `l` with the run's pointers: forward x, w, y; backward data dy, w, dx; backward weights x, dy, dw.
pub fn bind(mut l: Launch, p: &Problem, b: &Buffers) -> Launch {
    let (data, filter, out) = match p.dir {
        Dir::Fwd => (b.x, b.w, b.y),
        Dir::BwdData => (b.y, b.w, b.x),
        Dir::BwdFilter => (b.x, b.y, b.w),
    };
    for (at, ptr) in [(DATA, data), (FILTER, filter), (OUT, out)] {
        l.args.0[at..at + 8].copy_from_slice(&ptr.to_le_bytes());
    }
    l
}

/// The fused solver's bias and activation (`ConvBinWinogradRxSf2x3g1Fused::GetSolution`): the kernel adds the bias
/// when the plan has one (`F_BIAS`), and applies a leaky RELU of slope `leaky` when the plan has an activation
/// (`F_LEAKY_RELU`; its activation mode is left off), the slope being the activation's alpha for
/// `miopenActivationLEAKYRELU` and 0 otherwise.
pub struct Fused {
    pub bias: Option<u64>,
    pub leaky: Option<f32>,
}

/// Runs `ConvBinWinogradRxSf2x3g1Fused` (131, `src/solver/conv_winoRxS_fused.cpp`; float, forward, one group) from
/// `x` with filter `w` to `y`, on a device of `cus` compute units, one workgroup group per compute unit.
pub fn run_fused(h: &mut Handle, p: &Problem, x: u64, w: u64, y: u64, fused: &Fused, cus: usize) -> R {
    let v = View::of(p);
    if !v.all(miopenFloat) || v.dir != Dir::Fwd {
        return Err(miopenStatusInternalError);
    }
    let name = format!("miopenSp3AsmConv_v30_3_1_gfx9_fp32_f2x3_stride{}", v.stride[1]);
    let file = format!("Conv_Winograd_v30_3_1_fp32_f2x3_stride{}.s", v.stride[1]);
    const F_BIAS: i32 = 1 << 7;
    const F_LEAKY_RELU: i32 = 1 << 8;
    let flags = if fused.bias.is_some() { F_BIAS } else { 0 } | if fused.leaky.is_some() { F_LEAKY_RELU } else { 0 };
    let mut a = Args::default();
    for d in [v.n, v.c, v.i[1], v.i[2], v.k, cus] {
        a.i32(d as i32);
    }
    a.i32(flags).i32(0).u64(x).u64(w).u64(y).u64(0);
    for d in [v.f[1], v.f[2], v.pad[1], v.pad[2], v.o[1], v.o[2]] {
        a.i32(d as i32);
    }
    a.u64(fused.bias.unwrap_or(0)).u32(fused.leaky.unwrap_or(0.0).to_bits()).u32(0);
    a.u64(0).u64(0).u64(0).u64(0);
    for _ in 0..16 {
        a.i32(0);
    }
    super::asm::launch(h, &Launch { file, name, global: [(512 * cus) as u32, 1, 1], local: [512, 1, 1], args: a })
}
