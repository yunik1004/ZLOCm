//! fp8 reductions where NCCL refuses them (below sm_90: "FP8 reduction support begins with sm90 capable devices"),
//! as RCCL on gfx950 computes them: each rank's bytes are moved with NCCL as 8-bit integers (an all-gather, a
//! gather to the root, or an all-to-all for the reduce-scatter) into scratch memory the communicator keeps per
//! stream, then a kernel here reduces the ranks' slices in rank order on the stream.
//!
//! The arithmetic is RCCL's for gfx950 (`src/device/reduce_kernel.h:440-448`, `rccl_float8` being OCP's
//! `__hip_fp8_e4m3` and `rccl_bfloat8` `__hip_fp8_e5m2` there, `src/include/rccl_float8.h:44-54`):
//! - sums are `hadd`: both values to f16 (exact), added in f16, converted back by `v_cvt_scalef32_pk_fp8_f16`
//!   (rounded to nearest even, without saturation: out of range is NaN in E4M3 and the largest finite value in
//!   E5M2, zlocm's model of gfx950's conversion, `zlocm_ptx::gfx9::to_fp8`);
//! - products, minima and maxima are in single precision (`fminf`/`fmaxf`, which return the number of a NaN and a
//!   number), converted back by `rccl_float8(float)`, which saturates to the finite range (`__HIP_SATFINITE`);
//! - averages and pre-multiplied sums multiply each rank's value by the scalar first (`FuncPreMulSum<rccl_float8>`:
//!   `rccl_float8(float(x) * scalar)`), the average's scalar being `rccl_float8(float(1.0 / nRanks))`
//!   (`src/enqueue.cc:2562-2580`), then add.
//!
//! The same kernels add the bias of an fp8 all-reduce with bias (`bias`).

use crate::{Stream, ncclComm_t, ncclResult_t, result};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;

/// The largest finite magnitudes: E4M3's 448, E5M2's 57344 (as f32 bits).
const MAX: [u32; 2] = [0x43E0_0000, 0x4760_0000];

/// The f32 value of an E4M3 (or E5M2, `bf8`) byte.
pub fn from_fp8(b: u8, bf8: bool) -> f32 {
    let sign = if b & 0x80 != 0 { -1.0 } else { 1.0 };
    let (mag, mbits, bias) = (b & 0x7F, if bf8 { 2 } else { 3 }, if bf8 { 15 } else { 7 });
    let (e, m) = (i32::from(mag >> mbits), f32::from(mag & ((1 << mbits) - 1)));
    if bf8 && e == 31 {
        return if m == 0.0 { sign * f32::INFINITY } else { f32::NAN };
    }
    if !bf8 && mag == 0x7F {
        return f32::NAN;
    }
    let scale = (1 << mbits) as f32;
    sign * if e == 0 { m / scale * 2f32.powi(1 - bias) } else { (1.0 + m / scale) * 2f32.powi(e - bias) }
}

/// The E4M3 (or E5M2, `bf8`) byte of `x`, rounded to nearest even; `satfinite` saturates out-of-range values and
/// infinities to the largest finite magnitude, as `rccl_float8(float)`; otherwise they are as gfx950 converts
/// (`to_fp8` in the kernels). A NaN keeps its sign.
pub fn to_fp8(x: f32, bf8: bool, satfinite: bool) -> u8 {
    let mut x = x;
    let max = f32::from_bits(MAX[bf8 as usize]);
    if satfinite && x.abs() > max {
        x = max.copysign(x);
    }
    let bits = x.to_bits();
    let a = bits & 0x7FFF_FFFF;
    let (rebias, shift, normal, scale, top, over, nan) = if bf8 {
        (0x3800_0000u32, 21, 0x3880_0000u32, 65536.0f32, 0x7B, 0x7B, 0x7E)
    } else {
        (0x3C00_0000, 20, 0x3C80_0000, 512.0, 0x7E, 0x7F, 0x7F)
    };
    let mut r = if a < normal {
        (f32::from_bits(a) * scale).round_ties_even() as u32
    } else {
        let d = a.wrapping_sub(rebias);
        d.wrapping_add((1 << (shift - 1)) - 1 + ((d >> shift) & 1)) >> shift
    };
    if r > top {
        r = over;
    }
    if a > 0x7F80_0000 {
        r = nan;
    }
    (r | ((bits >> 24) & 0x80)) as u8
}

/// The kernel's name for `ncclDataType_t` `t` (10 E4M3, 11 E5M2) and the combining operation.
pub fn name(t: c_int, op: &str) -> String {
    format!("fp8_{}_{op}", if t == 11 { "e5m2" } else { "e4m3" })
}

/// PTX: the f32 bits of the fp8 byte in `b` into `d` (the same reading as `zlocm_ptx::gfx9::from_fp8`).
fn from(bf8: bool, b: &str, d: &str) -> String {
    if bf8 {
        // E5M2 is the high byte of an f16.
        return format!("  {{ .reg .b16 %h; shl.b32 {d}, {b}, 8; cvt.u16.u32 %h, {d}; cvt.f32.f16 {d}, %h; }}\n");
    }
    format!(
        "  {{ .reg .b32 %a, %s; .reg .pred %q;\n  and.b32 %a, {b}, 0x7F; shl.b32 {d}, %a, 20; add.u32 {d}, {d}, 0x3C000000;\n  \
         and.b32 %s, {b}, 7; cvt.rn.f32.u32 %s, %s; mul.f32 %s, %s, 0f3B000000;\n  \
         setp.lt.u32 %q, %a, 8; selp.b32 {d}, %s, {d}, %q;\n  \
         setp.eq.u32 %q, %a, 0x7F; selp.b32 {d}, 0x7FC00000, {d}, %q;\n  \
         and.b32 %s, {b}, 0x80; shl.b32 %s, %s, 24; or.b32 {d}, {d}, %s; }}\n"
    )
}

/// PTX: the fp8 byte of the f32 bits in `x` into `d`, rounded to nearest even (`to_fp8`); `sat` first clamps a
/// number past the largest finite magnitude to it.
fn to(bf8: bool, sat: bool, x: &str, d: &str) -> String {
    let (rebias, shift, normal, scale, max, over, nan) = if bf8 {
        (0x3800_0000u32, 21, 0x3880_0000u32, "0f47800000", 0x7B, 0x7B, 0x7E)
    } else {
        (0x3C00_0000, 20, 0x3C80_0000, "0f44000000", 0x7E, 0x7F, 0x7F)
    };
    let mut s = String::from("  { .reg .b32 %x, %a, %s, %r, %l; .reg .pred %q;\n");
    s += &format!("  mov.b32 %x, {x};\n");
    if sat {
        s += &format!(
            "  abs.f32 %a, %x; setp.gt.f32 %q, %a, 0f{:08X}; and.b32 %s, %x, 0x80000000; or.b32 %s, %s, 0x{:08X}; \
             selp.b32 %x, %s, %x, %q;\n",
            MAX[bf8 as usize], MAX[bf8 as usize]
        );
    }
    s += &format!("  and.b32 %a, %x, 0x7FFFFFFF; mul.f32 %s, %a, {scale}; cvt.rni.u32.f32 %s, %s;\n");
    s += &format!(
        "  sub.u32 %r, %a, {rebias}; shr.u32 %l, %r, {shift}; and.b32 %l, %l, 1; add.u32 %r, %r, {}; \
         add.u32 %r, %r, %l; shr.u32 %r, %r, {shift};\n",
        (1u32 << (shift - 1)) - 1
    );
    s += &format!("  setp.lt.u32 %q, %a, {normal}; selp.b32 %r, %s, %r, %q;\n");
    s += &format!("  setp.gt.u32 %q, %r, {max}; selp.b32 %r, {over}, %r, %q;\n");
    s += &format!("  setp.gt.u32 %q, %a, 0x7F800000; selp.b32 %r, {nan}, %r, %q;\n");
    s += &format!("  shr.u32 %s, %x, 24; and.b32 %s, %s, 0x80; or.b32 {d}, %r, %s; }}\n");
    s
}

/// PTX: the byte in `a` combined with the byte in `x` by `op`, into `a` (RCCL's arithmetic, above).
fn combine(bf8: bool, op: &str, a: &str, x: &str) -> String {
    let mut s = String::from("  { .reg .b32 %fa, %fx; .reg .b16 %ha, %hx;\n");
    s += &from(bf8, a, "%fa");
    s += &from(bf8, x, "%fx");
    match op {
        "sum" => {
            // hadd: f16 operands (exact), an f16 sum rounded to nearest even.
            s +=
                "  cvt.rn.f16.f32 %ha, %fa; cvt.rn.f16.f32 %hx, %fx; add.rn.f16 %ha, %ha, %hx; cvt.f32.f16 %fa, %ha;\n";
            s += &to(bf8, false, "%fa", a);
        }
        _ => {
            s += &match op {
                "prod" => "  mul.rn.f32 %fa, %fa, %fx;\n".to_string(),
                _ => format!("  {op}.f32 %fa, %fa, %fx;\n"),
            };
            s += &to(bf8, true, "%fa", a);
        }
    }
    s + "  }\n"
}

/// PTX: the byte in `b` multiplied by the f32 scalar in `%r10` when `%p3` (a pre-multiplied operation), saturated.
fn pre(bf8: bool, b: &str, label: &str) -> String {
    format!(
        "  @!%p3 bra {label};\n  {{ .reg .b32 %fb;\n{}  mul.rn.f32 %fb, %fb, %r10;\n{}  }}\n{label}:\n",
        from(bf8, b, "%fb"),
        to(bf8, true, "%fb", b)
    )
}

/// Applies the same fp8 arithmetic to one source and an optional bias as a regular reduction.
pub(crate) fn one_rank_body(bf8: bool, op: crate::one_rank::Op) -> String {
    use crate::one_rank::Op;
    let mut body = String::from("  ld.global.u8 %r11, [%rd11];\n");
    if op == Op::PreMulSum {
        body += "  cvt.u32.u64 %r12, %rd5;\n  and.b32 %r12, %r12, 255;\n  setp.eq.u64 %p3, %rd5, %rd5;\n";
        body += &from(bf8, "%r12", "%r10");
        body += &pre(bf8, "%r11", "pre_done");
    }
    body += "  @!%p2 bra store;\n  ld.global.u8 %r13, [%rd12];\n";
    match op {
        Op::Sum | Op::PreMulSum => body += &combine(bf8, "sum", "%r11", "%r13"),
        Op::Product => body += &combine(bf8, "prod", "%r11", "%r13"),
        Op::MinMax => {
            body += "  and.b64 %rd17, %rd5, 1;\n  setp.eq.u64 %p4, %rd17, 0;\n  @%p4 bra minimum;\n";
            body += &combine(bf8, "max", "%r11", "%r13");
            body += "  bra store;\nminimum:\n";
            body += &combine(bf8, "min", "%r11", "%r13");
        }
    }
    body + "store:\n  st.global.u8 [%rd13], %r11;\n"
}

/// The PTX module of the reduction kernels: `fp8_<e4m3|e5m2>_<sum|prod|max|min>(dst, src, stride, slices, n,
/// into, pre, scalar)`, each `dst[i] = op(…op(op(first, s₁[i]), s₂[i])…)` for i < n over the slices
/// `src + k × stride` (k < slices), `first` being `dst[i]` when `into` (the bias, a slice of `src` added to it) and
/// the first slice otherwise. A `pre` of 1 multiplies each slice's value (not `dst`'s) by the fp8 scalar in the
/// low byte of `scalar`, 2 by the one at the device address `scalar`.
pub fn ptx() -> String {
    let mut s = String::from(".version 7.0\n.target sm_70\n.address_size 64\n");
    for t in [10, 11] {
        let bf8 = t == 11;
        for op in ["sum", "prod", "max", "min"] {
            let k = name(t, op);
            s += &format!(
                "\n.visible .entry {k}(.param .u64 p0, .param .u64 p1, .param .u64 p2, .param .u64 p3, .param .u64 p4, \
                 .param .u64 p5, .param .u64 p6, .param .u64 p7)\n{{\n  .reg .pred %p<4>;\n  .reg .b32 %r<16>;\n  \
                 .reg .b64 %rd<20>;\n  ld.param.u64 %rd1, [p0];\n  ld.param.u64 %rd2, [p1];\n  \
                 ld.param.u64 %rd3, [p2];\n  ld.param.u64 %rd4, [p3];\n  ld.param.u64 %rd5, [p4];\n  \
                 ld.param.u64 %rd6, [p5];\n  ld.param.u64 %rd7, [p6];\n  ld.param.u64 %rd8, [p7];\n  \
                 cvta.to.global.u64 %rd1, %rd1;\n  cvta.to.global.u64 %rd2, %rd2;\n  mov.b32 %r10, 0f3F800000;\n  \
                 setp.ne.u64 %p3, %rd7, 0;\n  @!%p3 bra scaled;\n  cvt.u32.u64 %r1, %rd8;\n  \
                 setp.eq.u64 %p1, %rd7, 2;\n  @!%p1 bra immediate;\n  cvta.to.global.u64 %rd9, %rd8;\n  \
                 ld.global.u8 %r1, [%rd9];\nimmediate:\n  and.b32 %r1, %r1, 255;\n{}scaled:\n  \
                 mov.u32 %r4, %ctaid.x;\n  mov.u32 %r5, %ntid.x;\n  mov.u32 %r6, %tid.x;\n  \
                 mul.wide.u32 %rd10, %r4, %r5;\n  cvt.u64.u32 %rd12, %r6;\n  add.u64 %rd10, %rd10, %rd12;\n  \
                 mov.u32 %r7, %nctaid.x;\n  mul.wide.u32 %rd11, %r7, %r5;\nloop:\n  setp.ge.u64 %p1, %rd10, %rd5;\n  \
                 @%p1 bra done;\n  add.u64 %rd12, %rd1, %rd10;\n  add.u64 %rd13, %rd2, %rd10;\n  mov.u64 %rd14, 0;\n  \
                 setp.ne.u64 %p2, %rd6, 0;\n  @!%p2 bra first;\n  ld.global.u8 %r2, [%rd12];\n  bra inner;\nfirst:\n  \
                 ld.global.u8 %r2, [%rd13];\n{}  mov.u64 %rd14, 1;\ninner:\n  setp.ge.u64 %p1, %rd14, %rd4;\n  \
                 @%p1 bra store;\n  mad.lo.u64 %rd15, %rd14, %rd3, %rd13;\n  ld.global.u8 %r3, [%rd15];\n{}{}  \
                 add.u64 %rd14, %rd14, 1;\n  bra inner;\nstore:\n  st.global.u8 [%rd12], %r2;\n  \
                 add.u64 %rd10, %rd10, %rd11;\n  bra loop;\ndone:\n  ret;\n}}\n",
                from(bf8, "%r1", "%r10"),
                pre(bf8, "%r2", "pre_first"),
                pre(bf8, "%r3", "pre_slice"),
                combine(bf8, op, "%r2", "%r3"),
            );
        }
    }
    s
}

/// The operation's name and how each rank's value is scaled first: `(op, pre, scalar)`, `pre` and `scalar` as the
/// kernel takes them (`ptx`); None for an operation that is neither RCCL's nor one this communicator created for
/// this type (`ncclInvalidArgument`, as RCCL's `hostToDevRedOp`).
pub fn operation(comm: ncclComm_t, datatype: c_int, op: c_int, ranks: c_int) -> Option<(&'static str, u64, u64)> {
    let bf8 = datatype == 11;
    Some(match op {
        0 => ("sum", 0, 0),
        1 => ("prod", 0, 0),
        2 => ("max", 0, 0),
        3 => ("min", 0, 0),
        4 => ("sum", 1, u64::from(to_fp8((1.0 / f64::from(ranks)) as f32, bf8, true))),
        _ => {
            let ops = USER_OPS.lock().unwrap_or_else(|e| e.into_inner());
            let &(t, pre, scalar) = ops.as_ref()?.get(&(comm as usize, op))?;
            if t != datatype {
                return None;
            }
            ("sum", pre, scalar)
        }
    })
}

/// fp8 pre-multiplied sums this library's communicators created: `(comm, op)` to `(datatype, pre, scalar)`.
static USER_OPS: Mutex<Option<HashMap<(usize, c_int), UserOp>>> = Mutex::new(None);

/// A pre-multiplied sum's `(datatype, pre, scalar)`, `pre` and `scalar` as the kernels take them.
type UserOp = (c_int, u64, u64);

/// Notes a pre-multiplied sum NCCL created for fp8 `datatype` (`ncclRedOpCreatePreMulSum`): its scalar, the byte
/// itself when `residence` is host-immediate (1), else the device address (`ncclScalarDevice`, read when the
/// reduction runs, as RCCL's `scalarArgIsPtr`).
///
/// # Safety
/// `scalar` points at one byte for a host-immediate scalar.
pub unsafe fn created(comm: ncclComm_t, op: c_int, datatype: c_int, residence: c_int, scalar: *const c_void) {
    let (pre, value) = if residence == 1 {
        // SAFETY: as the caller promises.
        (1, u64::from(unsafe { *scalar.cast::<u8>() }))
    } else {
        (2, scalar as u64)
    };
    USER_OPS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert((comm as usize, op), (datatype, pre, value));
}

/// Forgets a destroyed operation, or every operation of a destroyed communicator (`op` None).
pub fn destroyed(comm: ncclComm_t, op: Option<c_int>) {
    if let Some(ops) = USER_OPS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        ops.retain(|&(c, o), _| c != comm as usize || op.is_some_and(|op| op != o));
    }
}

/// Scratch memory of a communicator on a stream: chunks used in order, from the first again once nothing that was
/// placed in them can still be waiting (outside a group, with no reduction of the communicator still waiting for
/// NCCL), so that steady use allocates nothing.
struct Arena {
    ctx: usize,
    chunks: Vec<(u64, usize)>,
    cur: usize,
    off: usize,
}

static ARENAS: Mutex<Option<HashMap<(usize, usize), Arena>>> = Mutex::new(None);

/// `bytes` of scratch memory for `comm` on `stream`, in context `ctx`, 256-byte aligned.
pub(crate) fn scratch(
    comm: ncclComm_t,
    stream: Stream,
    ctx: zlocm_cuda::CUcontext,
    bytes: usize,
) -> Result<u64, ncclResult_t> {
    let d = zlocm_cuda::driver().map_err(|_| result::SYSTEM_ERROR)?;
    let mut arenas = ARENAS.lock().unwrap_or_else(|e| e.into_inner());
    let arena = arenas.get_or_insert_with(HashMap::new).entry((comm as usize, stream as usize)).or_insert(Arena {
        ctx: ctx as usize,
        chunks: Vec::new(),
        cur: 0,
        off: 0,
    });
    if crate::bias::group_state().0 == 0 && crate::bias::waiting(comm) == 0 {
        (arena.cur, arena.off) = (0, 0);
    }
    let bytes = bytes.max(1).next_multiple_of(256);
    while arena.cur < arena.chunks.len() {
        let (base, size) = arena.chunks[arena.cur];
        if arena.off + bytes <= size {
            let at = base + arena.off as u64;
            arena.off += bytes;
            return Ok(at);
        }
        (arena.cur, arena.off) = (arena.cur + 1, 0);
    }
    let size = bytes.max(arena.chunks.last().map_or(0, |c| c.1 * 2)).max(1 << 20);
    let mut p = 0;
    // SAFETY: the stream's context, current for the allocation and popped after it.
    let r = unsafe {
        if (d.cuCtxPushCurrent_v2)(ctx) != 0 {
            return Err(result::INTERNAL_ERROR);
        }
        let r = (d.cuMemAlloc_v2)(&mut p, size);
        let mut popped = std::ptr::null_mut();
        (d.cuCtxPopCurrent_v2)(&mut popped);
        r
    };
    if r != 0 {
        return Err(result::UNHANDLED_CUDA_ERROR);
    }
    arena.chunks.push((p, size));
    (arena.cur, arena.off) = (arena.chunks.len() - 1, bytes);
    Ok(p)
}

/// Frees `comm`'s scratch memory (destroyed or aborted).
pub fn forget(comm: ncclComm_t) {
    let Ok(d) = zlocm_cuda::driver() else { return };
    let mut arenas = ARENAS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(arenas) = arenas.as_mut() else { return };
    let mine: Vec<_> = arenas.keys().filter(|k| k.0 == comm as usize).copied().collect();
    for k in mine {
        let Some(a) = arenas.remove(&k) else { continue };
        // SAFETY: memory this module allocated in the arena's context, which is made current to free it.
        unsafe {
            if (d.cuCtxPushCurrent_v2)(a.ctx as zlocm_cuda::CUcontext) != 0 {
                continue;
            }
            for (p, _) in a.chunks {
                (d.cuMemFree_v2)(p);
            }
            let mut popped = std::ptr::null_mut();
            (d.cuCtxPopCurrent_v2)(&mut popped);
        }
    }
    destroyed(comm, None);
}

/// Whether NCCL refuses to reduce `datatype` on `comm`'s device: fp8 below compute capability 9.
pub(crate) fn emulated(comm: ncclComm_t, datatype: c_int) -> Result<bool, ncclResult_t> {
    if !(10..=11).contains(&datatype) {
        return Ok(false);
    }
    let mut device = -1;
    // SAFETY: the caller's communicator; the device is written.
    let r = unsafe { crate::ncclCommCuDevice(comm, &mut device) };
    if r != result::SUCCESS {
        return Err(r);
    }
    let d = zlocm_cuda::driver().map_err(|_| result::SYSTEM_ERROR)?;
    let mut major = 0;
    // SAFETY: the driver writes the attribute of the communicator's device.
    if unsafe { (d.cuDeviceGetAttribute)(&mut major, zlocm_cuda::attr::COMPUTE_CAPABILITY_MAJOR, device) } != 0 {
        return Err(result::UNHANDLED_CUDA_ERROR);
    }
    Ok(major < 9)
}

/// Launches the reduction `ptx` describes on `stream` (`op` an `ncclRedOp_t` for its operation's name): what the
/// collectives run once the slices are in place.
///
/// # Safety
/// `dst` holds `n` bytes and `src` `slices` slices of `n` bytes, `stride` apart, on the stream's device.
#[allow(clippy::too_many_arguments)]
pub unsafe fn reduce(
    dst: u64,
    src: u64,
    stride: usize,
    slices: usize,
    n: usize,
    datatype: c_int,
    op: c_int,
    into: bool,
    (pre, scalar): (u64, u64),
    stream: Stream,
) -> ncclResult_t {
    let (ctx, kernel) =
        match crate::bias::context_of(stream).and_then(|c| Ok((c, crate::bias::resolve(c, datatype, op)?))) {
            Ok(v) => v,
            Err(r) => return r,
        };
    let params = [dst, src, stride as u64, slices as u64, n as u64, into as u64, pre, scalar];
    let b = crate::bias::Bias { params, nparams: 8, count: n, comm: std::ptr::null_mut(), stream, ctx, kernel };
    // SAFETY: as the caller promises.
    unsafe { b.launch() }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rccl/fp8.rs"]
mod tests;
