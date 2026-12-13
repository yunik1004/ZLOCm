//! MIOpen's `fft` convolution solver (registry id 34) on zlocm's port of its OpenCL kernels (`kernels/conv_fft.cuh`,
//! from `MIOpenConvFFT.cl`): the seven kernels `fft::GetSolution` launches (`projects/miopen/src/solver/conv/
//! fft.cpp:205-507`), with its launch shapes, compile-time choices and workspace layout, one module per image size,
//! direction and complex-GEMM variant.

use super::algo::{Buffers, Dir, Problem};
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::{Kernels, Shape};

macro_rules! fft_modules {
    ($($name:ident = $file:literal),* $(,)?) => {
        $(pub(crate) static $name: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/", $file)));)*
    };
}

fft_modules! {
    FFT_7_F0 = "conv_fft_7_f_c0.fatbin", FFT_7_F2 = "conv_fft_7_f_c2.fatbin",
    FFT_7_B0 = "conv_fft_7_b_c0.fatbin", FFT_7_B2 = "conv_fft_7_b_c2.fatbin",
    FFT_14_F0 = "conv_fft_14_f_c0.fatbin", FFT_14_F2 = "conv_fft_14_f_c2.fatbin",
    FFT_14_B0 = "conv_fft_14_b_c0.fatbin", FFT_14_B2 = "conv_fft_14_b_c2.fatbin",
    FFT_27_F0 = "conv_fft_27_f_c0.fatbin", FFT_27_F1 = "conv_fft_27_f_c1.fatbin",
    FFT_27_B0 = "conv_fft_27_b_c0.fatbin", FFT_27_B1 = "conv_fft_27_b_c1.fatbin",
    FFT_28_F0 = "conv_fft_28_f_c0.fatbin", FFT_28_F2 = "conv_fft_28_f_c2.fatbin",
    FFT_28_B0 = "conv_fft_28_b_c0.fatbin", FFT_28_B2 = "conv_fft_28_b_c2.fatbin",
}

/// Every FFT module, for `kernels::ready`.
pub(crate) static MODULES: [&Kernels; 16] = [
    &FFT_7_F0, &FFT_7_F2, &FFT_7_B0, &FFT_7_B2, &FFT_14_F0, &FFT_14_F2, &FFT_14_B0, &FFT_14_B2, &FFT_27_F0, &FFT_27_F1,
    &FFT_27_B0, &FFT_27_B1, &FFT_28_F0, &FFT_28_F2, &FFT_28_B0, &FFT_28_B2,
];

/// `struct CffParams` of `kernels/conv_fft_prelude.cuh`: the sizes MIOpen compiles in as `CFF_*`.
#[repr(C)]
#[derive(Clone, Copy)]
struct CffParams {
    batch: i32,
    nfilter: i32,
    channels: i32,
    halfw: i32,
}

/// `FFTConvParams::TransposePadding`.
const PADDING: usize = 64;

fn module(img: usize, backward: bool, choice: u32) -> &'static Kernels {
    match (img, backward, choice) {
        (7, false, 0) => &FFT_7_F0,
        (7, false, _) => &FFT_7_F2,
        (7, true, 0) => &FFT_7_B0,
        (7, true, _) => &FFT_7_B2,
        (14, false, 0) => &FFT_14_F0,
        (14, false, _) => &FFT_14_F2,
        (14, true, 0) => &FFT_14_B0,
        (14, true, _) => &FFT_14_B2,
        (27, false, 0) => &FFT_27_F0,
        (27, false, _) => &FFT_27_F1,
        (27, true, 0) => &FFT_27_B0,
        (27, true, _) => &FFT_27_B1,
        (_, false, 0) => &FFT_28_F0,
        (_, false, _) => &FFT_28_F2,
        (_, true, 0) => &FFT_28_B0,
        (_, true, _) => &FFT_28_B2,
    }
}

/// A launch of `global` work-items in groups of `local` (each a multiple of its group).
fn shape(global: [usize; 3], local: [usize; 3]) -> Shape {
    let g = |i: usize| (global[i] / local[i]) as u32;
    Shape { grid: (g(0), g(1), g(2)), block: (local[0] as u32, local[1] as u32, local[2] as u32), shared: 0 }
}

/// `cgemm_grid` (`fft.cpp:47-111`): the complex GEMM's launch for `choice`.
fn cgemm_shape(choice: u32, n_tile: usize, out_c: usize, out_n: usize) -> Shape {
    let (thread_tile, group, local) = match choice {
        1 => (4, 16, [16, 16, 1]),
        2 => (4, 4, [64, 1, 1]),
        _ => (2, 4, [64, 1, 1]),
    };
    let macro_tile = group * thread_tile;
    let groups = |size: usize| size / macro_tile + usize::from((size / macro_tile) * macro_tile < size);
    let global = [groups(out_c) * local[0], groups(out_n) * local[1], n_tile];
    shape(global, local)
}

/// Runs `fft` on `p` with the buffers `b`: `workspace` bytes (the solver's) at `b.ws`; UnknownError when the
/// workspace is short, as MIOpen's invoker throws.
pub fn run(h: &Handle, p: &Problem, b: Buffers, workspace: usize) -> R {
    if b.ws == 0 || b.ws_size < workspace {
        return Err(miopenStatusUnknownError);
    }
    let fwd = p.dir == Dir::Fwd;
    // MIOpen's `in` is x forward and y backward; `out` the other.
    let (input, output) = if fwd { (&p.x, &p.y) } else { (&p.y, &p.x) };
    let (in_n, in_c, img) = (input.lens[0], input.lens[1], input.lens[2]);
    let (out_n, out_c) = (output.lens[0], output.lens[1]);
    let (pin, pout) = if fwd { (b.x, b.y) } else { (b.y, b.x) };
    let n_tile = match img {
        7 => 12 * (1 + 12 / 2),
        14 => 18 * (1 + 18 / 2),
        _ => 32 * (1 + 32 / 2),
    };
    let halfw = workspace / (4 * 2 * 2);
    // FFT and transpose launch shapes (`fft.cpp:226-327`).
    let (fft_local, per) = match img {
        7 => (192, 16),
        14 => (128, 4),
        _ => (64, 1),
    };
    let fft = |count: usize| shape([count / per * fft_local, 1, 1], [fft_local, 1, 1]);
    let mod16 = |count: usize| !(count >= 64 && count.is_multiple_of(32));
    let transpose = |count: usize, width: usize| {
        let blocks =
            if matches!(img, 7 | 14) { (1 + n_tile / 16) * (count / 16) } else { (n_tile / width) * (count / width) };
        shape([blocks * 256, 1, 1], [256, 1, 1])
    };
    let width = |count: usize| if matches!(img, 7 | 14) || mod16(count) { 16 } else { 32 };
    let name = |base: &str, count: usize| {
        if matches!(img, 27 | 28) && mod16(count) { format!("{base}_mod16") } else { base.to_owned() }
    };
    let mut choice = match img {
        27 => 1,
        _ => 2,
    };
    // Variant 1 only sums complete groups of 16 channels. Variant 0 includes the tail.
    if in_n < 16 || in_c < 16 || out_c < 16 || (choice == 1 && !in_c.is_multiple_of(16)) {
        choice = 0;
    }
    let k = module(img, !fwd, choice);
    let cff = CffParams { batch: in_n as i32, nfilter: out_c as i32, channels: in_c as i32, halfw: halfw as i32 };
    let ws = b.ws;
    let (cin, cwe, cout) = (in_n * in_c, in_c * out_c, out_n * out_c);
    // SAFETY: the buffers are the problem's packed NCHW tensors and `workspace` bytes of workspace, as MIOpen's
    // invoker passes them.
    unsafe {
        kernels::launch(k, h, "MIOpenConvFFT_fwd_in", fft(cin), &zlocm_kernels::args![pin, ws, cff])?;
        kernels::launch(k, h, "MIOpenConvFFT_fwd_we", fft(cwe), &zlocm_kernels::args![b.w, ws, cff])?;
        // The 7x7 kernels transform in place of the front transposes (`skip_front_transposes`).
        if img != 7 {
            let n = name("MIOpenConvFFT_transpose_in", cin);
            kernels::launch(k, h, &n, transpose(cin, width(cin)), &zlocm_kernels::args![ws, cff])?;
            let n = name("MIOpenConvFFT_transpose_we", cwe);
            kernels::launch(k, h, &n, transpose(cwe, width(cwe)), &zlocm_kernels::args![ws, cff])?;
        }
        let u = |x: usize| x as u32;
        let args = zlocm_kernels::args![
            ws,
            0u32,
            u(halfw + n_tile * (in_n * in_c + PADDING)),
            u(halfw),
            u(out_c),
            u(out_n * out_c + PADDING),
            u(in_c),
            u(in_c * out_c + PADDING),
            u(in_c),
            u(in_n * in_c + PADDING),
            u(out_c),
            u(in_n),
            u(n_tile),
            u(in_c),
            cff
        ];
        kernels::launch(k, h, "MIOpenConvFFT_cgemm", cgemm_shape(choice, n_tile, out_c, out_n), &args)?;
        let n = name("MIOpenConvFFT_transpose_out", cout);
        kernels::launch(k, h, &n, transpose(cout, width(cout)), &zlocm_kernels::args![ws, cff])?;
        kernels::launch(k, h, "MIOpenConvFFT_inv_out", fft(cout), &zlocm_kernels::args![ws, pout, cff])
    }
}
