//! The `ncclLaunchOneRank` ABI applies the device reduction's pre-operation and optional bias.

use super::*;
use std::ptr::null_mut;

#[repr(C)]
pub struct DevRedOp {
    op: c_int,
    _proxy_op: c_int,
    scalar_is_pointer: bool,
    scalar: u64,
}

const _: () = assert!(size_of::<DevRedOp>() == 24 && std::mem::offset_of!(DevRedOp, scalar) == 16);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Sum,
    Product,
    MinMax,
    PreMulSum,
}

impl Op {
    const ALL: [Self; 4] = [Self::Sum, Self::Product, Self::MinMax, Self::PreMulSum];

    fn named(self, datatype: c_int) -> String {
        let op = match self {
            Self::Sum => "sum",
            Self::Product => "prod",
            Self::MinMax => "minmax",
            Self::PreMulSum => "premul",
        };
        format!("one_rank_{datatype}_{op}")
    }
}

#[unsafe(export_name = "_Z17ncclLaunchOneRankPvPKvm16ncclDevRedOpFull14ncclDataType_tP12ihipStream_tS1_")]
pub unsafe extern "C" fn ncclLaunchOneRank(
    dst: *mut c_void,
    src: *const c_void,
    count: usize,
    reduction: DevRedOp,
    datatype: c_int,
    stream: Stream,
    acc: *const c_void,
) -> ncclResult_t {
    call("ncclLaunchOneRank", || {
        let Some(bytes) = element_bytes(datatype).and_then(|width| count.checked_mul(width)) else {
            return result::INVALID_ARGUMENT;
        };
        if count == 0 {
            return result::SUCCESS;
        }
        if dst.is_null() || src.is_null() {
            return result::INVALID_ARGUMENT;
        }
        if acc.is_null() && reduction.op != 3 {
            // Without a pre-operation or bias, RCCL copies the input only when out of place.
            return if std::ptr::eq(dst, src) {
                result::SUCCESS
            } else {
                // SAFETY: the buffers and stream have the properties this entry point requires.
                unsafe { host_compat::copy_on_stream(dst, src, bytes, stream) }
            };
        }
        let op = match reduction.op {
            0 | 4 => Op::Sum,
            1 => Op::Product,
            2 => Op::MinMax,
            3 => Op::PreMulSum,
            _ => return result::INVALID_ARGUMENT,
        };
        if reduction.scalar_is_pointer && reduction.scalar == 0 && matches!(op, Op::MinMax | Op::PreMulSum) {
            return result::INVALID_ARGUMENT;
        }
        let (ctx, kernel) = match bias::context_of(stream)
            .and_then(|ctx| Ok((ctx, bias::resolve_one_rank(ctx, datatype, &op.named(datatype))?)))
        {
            Ok(v) => v,
            Err(r) => return r,
        };
        let bias = bias::Bias {
            params: [
                dst as u64,
                src as u64,
                acc as u64,
                count as u64,
                reduction.scalar,
                u64::from(reduction.scalar_is_pointer),
                0,
                0,
            ],
            nparams: 6,
            count,
            comm: null_mut(),
            stream,
            ctx,
            kernel,
        };
        // SAFETY: the arguments of this kernel are the caller's device buffers and scalar.
        unsafe { bias.launch() }
    })
}

fn scalar_load(width: usize, used: bool) -> String {
    if !used {
        return String::new();
    }
    let load = match width {
        8 => "  ld.global.u64 %rd5, [%rd5];\n".to_owned(),
        n => format!("  ld.global.u{} %r7, [%rd5];\n  cvt.u64.u32 %rd5, %r7;\n", 8 * n),
    };
    format!("  setp.eq.u64 %p3, %rd6, 0;\n  @%p3 bra scalar_ready;\n{load}scalar_ready:\n")
}

fn integers(width: usize, op: Op) -> String {
    let bits = 8 * width;
    let ty = if width == 8 { "u64" } else { "u32" };
    let (a, b, mask) = if width == 8 { ("%rd15", "%rd16", "%rd5") } else { ("%r8", "%r9", "%r10") };
    let mut s = format!("  ld.global.u{bits} {a}, [%rd11];\n");
    if matches!(op, Op::MinMax | Op::PreMulSum) && width != 8 {
        s += "  cvt.u32.u64 %r10, %rd5;\n";
        if width != 4 {
            s += "  and.b32 %r10, %r10, 255;\n";
        }
    }
    if op == Op::PreMulSum {
        s += &format!("  mul.lo.{ty} {a}, {a}, {mask};\n");
    }
    s += &format!("  @!%p2 bra store;\n  ld.global.u{bits} {b}, [%rd12];\n");
    match op {
        Op::Sum | Op::PreMulSum => s += &format!("  add.{ty} {a}, {a}, {b};\n"),
        Op::Product => s += &format!("  mul.lo.{ty} {a}, {a}, {b};\n"),
        Op::MinMax => {
            let bty = if width == 8 { "b64" } else { "b32" };
            // RCCL orders integers by the bitwise-XOR key, including the sign bit for signed minima.
            s += &format!(
                "  xor.{bty} {a}, {a}, {mask};\n  xor.{bty} {b}, {b}, {mask};\n  min.{ty} {a}, {a}, {b};\n  xor.{bty} {a}, {a}, {mask};\n"
            );
        }
    }
    s + &format!("store:\n  st.global.u{bits} [%rd13], {a};\n")
}

fn floats(datatype: c_int, op: Op) -> String {
    let (ty, a, b, scalar, load_src, load_acc, load_scalar, store) = match datatype {
        6 => (
            "f16",
            "%rs1",
            "%rs2",
            "%rs3",
            "  ld.global.b16 %rs1, [%rd11];\n",
            "  ld.global.b16 %rs2, [%rd12];\n",
            "  cvt.u16.u64 %rs3, %rd5;\n",
            "  st.global.b16 [%rd13], %rs1;\n",
        ),
        7 => (
            "f32",
            "%f1",
            "%f2",
            "%f3",
            "  ld.global.f32 %f1, [%rd11];\n",
            "  ld.global.f32 %f2, [%rd12];\n",
            "  cvt.u32.u64 %r10, %rd5;\n  mov.b32 %f3, %r10;\n",
            "  st.global.f32 [%rd13], %f1;\n",
        ),
        8 => (
            "f64",
            "%fd1",
            "%fd2",
            "%fd3",
            "  ld.global.f64 %fd1, [%rd11];\n",
            "  ld.global.f64 %fd2, [%rd12];\n",
            "  mov.b64 %fd3, %rd5;\n",
            "  st.global.f64 [%rd13], %fd1;\n",
        ),
        _ => (
            "f32",
            "%f1",
            "%f2",
            "%f3",
            "  ld.global.b16 %rs1, [%rd11];\n  cvt.f32.bf16 %f1, %rs1;\n",
            "  ld.global.b16 %rs2, [%rd12];\n  cvt.f32.bf16 %f2, %rs2;\n",
            "  cvt.u16.u64 %rs3, %rd5;\n  cvt.f32.bf16 %f3, %rs3;\n",
            "  cvt.rn.bf16.f32 %rs1, %f1;\n  st.global.b16 [%rd13], %rs1;\n",
        ),
    };
    let mut s = load_src.to_owned();
    if op == Op::PreMulSum {
        s += load_scalar;
        s += &format!("  mul.rn.{ty} {a}, {a}, {scalar};\n");
        if datatype == 9 {
            // RCCL rounds the pre-multiplied value to bf16 before applying the bias.
            s += "  cvt.rn.bf16.f32 %rs1, %f1;\n  cvt.f32.bf16 %f1, %rs1;\n";
        }
    }
    s += "  @!%p2 bra store;\n";
    s += load_acc;
    match op {
        Op::Sum | Op::PreMulSum => s += &format!("  add.rn.{ty} {a}, {a}, {b};\n"),
        Op::Product => s += &format!("  mul.rn.{ty} {a}, {a}, {b};\n"),
        Op::MinMax => {
            s += &format!(
                "  and.b64 %rd17, %rd5, 1;\n  setp.ne.u64 %p4, %rd17, 0;\n  @%p4 max.{ty} {a}, {a}, {b};\n  @!%p4 min.{ty} {a}, {a}, {b};\n"
            );
        }
    }
    s + "store:\n" + store
}

pub(crate) fn ptx(fp8: bool, target: &str) -> String {
    let mut code = format!(".version 7.1\n.target {target}\n.address_size 64\n");
    let types = if fp8 { 10..=11 } else { 0..=9 };
    for datatype in types {
        let width = element_bytes(datatype).unwrap();
        for op in Op::ALL {
            let name = op.named(datatype);
            let scalar = scalar_load(width, matches!(op, Op::MinMax | Op::PreMulSum));
            let body = match datatype {
                0..=5 => integers(width, op),
                6..=9 => floats(datatype, op),
                _ => crate::fp8::one_rank_body(datatype == 11, op),
            };
            code += &format!(
                "\n.visible .entry {name}(.param .u64 dst, .param .u64 src, .param .u64 acc, .param .u64 n, \
                 .param .u64 scalar, .param .u64 is_ptr)\n{{\n  .reg .pred %p<5>;\n  .reg .b16 %rs<4>;\n  \
                 .reg .b32 %r<16>;\n  .reg .f32 %f<4>;\n  .reg .f64 %fd<4>;\n  .reg .b64 %rd<19>;\n  \
                 ld.param.u64 %rd1, [dst];\n  ld.param.u64 %rd2, [src];\n  ld.param.u64 %rd3, [acc];\n  \
                 ld.param.u64 %rd4, [n];\n  ld.param.u64 %rd5, [scalar];\n  ld.param.u64 %rd6, [is_ptr];\n  \
                 setp.ne.u64 %p2, %rd3, 0;\n{scalar}  mov.u32 %r1, %ctaid.x;\n  mov.u32 %r2, %ntid.x;\n  \
                 mov.u32 %r3, %tid.x;\n  mov.u32 %r4, %nctaid.x;\n  mul.wide.u32 %rd7, %r1, %r2;\n  \
                 cvt.u64.u32 %rd8, %r3;\n  add.u64 %rd7, %rd7, %rd8;\n  mul.wide.u32 %rd9, %r4, %r2;\nloop:\n  \
                 setp.ge.u64 %p1, %rd7, %rd4;\n  @%p1 bra done;\n  mul.lo.u64 %rd10, %rd7, {width};\n  \
                 add.u64 %rd11, %rd2, %rd10;\n  add.u64 %rd12, %rd3, %rd10;\n  add.u64 %rd13, %rd1, %rd10;\n  \
                 {body}  add.u64 %rd7, %rd7, %rd9;\n  bra loop;\ndone:\n  ret;\n}}\n"
            );
        }
    }
    code
}
