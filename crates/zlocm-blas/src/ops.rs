//! hipBLASLt's extension operations (`hipblasltExtSoftmax`, `hipblasltExtLayerNorm`, `hipblasltExtAMax`), as PTX
//! kernels this writes, loaded once into each context that runs them. Tensors are row-major `m x n`, as
//! hipBLASLt's; one block of `BLOCK` threads reduces each row (or, for the absolute maximum, the whole tensor).
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::hipblas::driver;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::sync::Mutex;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::{hipDataType, hipStream_t, hipblasStatus_t};

const BLOCK: u32 = 256;

/// The kernels, `softmax`, `layer_norm` and `amax`, in PTX.
fn ptx() -> String {
    let mut s = String::from(".version 7.0\n.target sm_52\n.address_size 64\n.shared .align 4 .f32 red[256];\n\n");
    let regs =
        "  .reg .pred %p<8>;\n  .reg .b16 %rs<4>;\n  .reg .b32 %r<32>;\n  .reg .f32 %f<32>;\n  .reg .b64 %rd<32>;\n";
    // %r3 the thread, %r20 its reduction slot.
    let prologue = "  mov.u32 %r2, %ctaid.x;\n  mov.u32 %r3, %tid.x;\n  mov.u32 %r21, red;\n  shl.b32 %r22, %r3, 2;\n  \
                    add.u32 %r20, %r21, %r22;\n";
    // A loop over the row's elements `%r4` (address `%rd7` in the row at `%rd4`) running `body`.
    let each = |label: &str, body: &str| {
        format!(
            "  mov.u32 %r4, %r3;\n{label}:\n  setp.ge.u32 %p1, %r4, %r1;\n  @%p1 bra {label}_end;\n  \
             mul.wide.u32 %rd6, %r4, 4;\n  add.u64 %rd7, %rd4, %rd6;\n  add.u64 %rd8, %rd5, %rd6;\n{body}  \
             add.u32 %r4, %r4, {BLOCK};\n  bra {label};\n{label}_end:\n"
        )
    };
    let row = "  mul.wide.u32 %rd3, %r2, %r1;\n  shl.b64 %rd3, %rd3, 2;\n  add.u64 %rd4, %rd2, %rd3;\n  \
               add.u64 %rd5, %rd1, %rd3;\n";
    // e^(x - max) of `%f2`, the maximum in `%f1`.
    let exp = "  sub.f32 %f2, %f2, %f1;\n  mul.f32 %f2, %f2, 0f3FB8AA3B;\n  ex2.approx.f32 %f2, %f2;\n";

    // softmax(out, in, n)
    s += &format!(
        ".visible .entry softmax(.param .u64 out, .param .u64 in, .param .u32 n)\n{{\n{regs}  \
         ld.param.u64 %rd1, [out];\n  ld.param.u64 %rd2, [in];\n  ld.param.u32 %r1, [n];\n  \
         cvta.to.global.u64 %rd1, %rd1;\n  cvta.to.global.u64 %rd2, %rd2;\n{prologue}{row}  mov.f32 %f1, 0fFF800000;\n"
    );
    s += &each("s_max", "  ld.global.f32 %f2, [%rd7];\n  max.f32 %f1, %f1, %f2;\n");
    s += &reduce("max", 1, "s_rmax");
    s += "  mov.f32 %f3, 0f00000000;\n";
    s += &each("s_sum", &format!("  ld.global.f32 %f2, [%rd7];\n{exp}  add.f32 %f3, %f3, %f2;\n"));
    s += &reduce("add", 3, "s_rsum");
    s += "  rcp.rn.f32 %f4, %f3;\n";
    s += &each(
        "s_out",
        &format!("  ld.global.f32 %f2, [%rd7];\n{exp}  mul.f32 %f2, %f2, %f4;\n  st.global.f32 [%rd8], %f2;\n"),
    );
    s += "  ret;\n}\n\n";

    // layer_norm(out, mean, invvar, in, gamma, beta, n, eps)
    s += &format!(
        ".visible .entry layer_norm(.param .u64 out, .param .u64 mean, .param .u64 invvar, .param .u64 in, \
         .param .u64 gamma, .param .u64 beta, .param .u32 n, .param .f32 eps)\n{{\n{regs}  \
         ld.param.u64 %rd1, [out];\n  ld.param.u64 %rd2, [in];\n  ld.param.u64 %rd10, [mean];\n  \
         ld.param.u64 %rd11, [invvar];\n  ld.param.u64 %rd12, [gamma];\n  ld.param.u64 %rd13, [beta];\n  \
         ld.param.u32 %r1, [n];\n  ld.param.f32 %f10, [eps];\n  cvta.to.global.u64 %rd1, %rd1;\n  \
         cvta.to.global.u64 %rd2, %rd2;\n{prologue}{row}  mov.f32 %f3, 0f00000000;\n"
    );
    s += &each("l_sum", "  ld.global.f32 %f2, [%rd7];\n  add.f32 %f3, %f3, %f2;\n");
    s += &reduce("add", 3, "l_rsum");
    s += "  cvt.rn.f32.u32 %f9, %r1;\n  div.rn.f32 %f5, %f3, %f9;\n  mov.f32 %f6, 0f00000000;\n";
    s += &each("l_var", "  ld.global.f32 %f2, [%rd7];\n  sub.f32 %f2, %f2, %f5;\n  fma.rn.f32 %f6, %f2, %f2, %f6;\n");
    s += &reduce("add", 6, "l_rvar");
    s += "  div.rn.f32 %f6, %f6, %f9;\n  add.f32 %f6, %f6, %f10;\n  sqrt.rn.f32 %f6, %f6;\n  rcp.rn.f32 %f7, %f6;\n  \
          setp.ne.u32 %p2, %r3, 0;\n  @%p2 bra l_stats_end;\n  mul.wide.u32 %rd14, %r2, 4;\n  \
          setp.eq.u64 %p4, %rd10, 0;\n  @%p4 bra l_mean_end;\n  cvta.to.global.u64 %rd15, %rd10;\n  \
          add.u64 %rd15, %rd15, %rd14;\n  st.global.f32 [%rd15], %f5;\nl_mean_end:\n  setp.eq.u64 %p4, %rd11, 0;\n  \
          @%p4 bra l_stats_end;\n  cvta.to.global.u64 %rd15, %rd11;\n  add.u64 %rd15, %rd15, %rd14;\n  \
          st.global.f32 [%rd15], %f7;\nl_stats_end:\n  setp.ne.u64 %p5, %rd12, 0;\n  setp.ne.u64 %p6, %rd13, 0;\n";
    s += &each(
        "l_out",
        "  ld.global.f32 %f2, [%rd7];\n  sub.f32 %f2, %f2, %f5;\n  mul.f32 %f2, %f2, %f7;\n  @!%p5 bra l_gamma_end;\n  \
         cvta.to.global.u64 %rd16, %rd12;\n  add.u64 %rd16, %rd16, %rd6;\n  ld.global.f32 %f8, [%rd16];\n  \
         mul.f32 %f2, %f2, %f8;\nl_gamma_end:\n  @!%p6 bra l_beta_end;\n  cvta.to.global.u64 %rd16, %rd13;\n  \
         add.u64 %rd16, %rd16, %rd6;\n  ld.global.f32 %f8, [%rd16];\n  add.f32 %f2, %f2, %f8;\nl_beta_end:\n  \
         st.global.f32 [%rd8], %f2;\n",
    );
    s += "  ret;\n}\n\n";

    // amax(out, in, count, in_half, out_half): one block.
    s += &format!(
        ".visible .entry amax(.param .u64 out, .param .u64 in, .param .u64 count, .param .u32 in_half, \
         .param .u32 out_half)\n{{\n{regs}  ld.param.u64 %rd1, [out];\n  ld.param.u64 %rd2, [in];\n  \
         ld.param.u64 %rd9, [count];\n  ld.param.u32 %r5, [in_half];\n  ld.param.u32 %r6, [out_half];\n  \
         cvta.to.global.u64 %rd1, %rd1;\n  cvta.to.global.u64 %rd2, %rd2;\n{prologue}  setp.ne.u32 %p5, %r5, 0;\n  \
         setp.ne.u32 %p6, %r6, 0;\n  mov.f32 %f1, 0f00000000;\n  cvt.u64.u32 %rd3, %r3;\n\
         a_loop:\n  setp.ge.u64 %p1, %rd3, %rd9;\n  @%p1 bra a_loop_end;\n  @%p5 bra a_half;\n  \
         shl.b64 %rd6, %rd3, 2;\n  add.u64 %rd7, %rd2, %rd6;\n  ld.global.f32 %f2, [%rd7];\n  bra a_got;\n\
         a_half:\n  shl.b64 %rd6, %rd3, 1;\n  add.u64 %rd7, %rd2, %rd6;\n  ld.global.b16 %rs1, [%rd7];\n  \
         cvt.f32.f16 %f2, %rs1;\na_got:\n  abs.f32 %f2, %f2;\n  max.f32 %f1, %f1, %f2;\n  \
         add.u64 %rd3, %rd3, {BLOCK};\n  bra a_loop;\na_loop_end:\n"
    );
    s += &reduce("max", 1, "a_rmax");
    s += "  setp.ne.u32 %p2, %r3, 0;\n  @%p2 bra a_end;\n  @%p6 bra a_out_half;\n  st.global.f32 [%rd1], %f1;\n  \
          bra a_end;\na_out_half:\n  cvt.rn.f16.f32 %rs2, %f1;\n  st.global.b16 [%rd1], %rs2;\na_end:\n  ret;\n}\n";
    s
}

/// A tree reduction of `%f{v}` over the block with `op`, leaving the result in `%f{v}` of every thread.
fn reduce(op: &str, v: u32, label: &str) -> String {
    let mut s = format!("  st.shared.f32 [%r20], %f{v};\n  bar.sync 0;\n");
    let mut k = BLOCK / 2;
    while k >= 1 {
        s += &format!(
            "  setp.lt.u32 %p3, %r3, {k};\n  @!%p3 bra {label}_{k};\n  ld.shared.f32 %f20, [%r20];\n  \
             ld.shared.f32 %f21, [%r20+{}];\n  {op}.f32 %f20, %f20, %f21;\n  st.shared.f32 [%r20], %f20;\n\
             {label}_{k}:\n  bar.sync 0;\n",
            4 * k
        );
        k /= 2;
    }
    s + &format!("  ld.shared.f32 %f{v}, [red];\n  bar.sync 0;\n")
}

/// The kernels' functions in the current context.
#[derive(Clone, Copy)]
struct Kernels {
    softmax: usize,
    layer_norm: usize,
    amax: usize,
}

fn kernels() -> Result<Kernels, u32> {
    static LOADED: Mutex<Option<HashMap<usize, Kernels>>> = Mutex::new(None);
    let d = driver().ok_or(HIPBLAS_STATUS_NOT_INITIALIZED)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: the driver writes the current context.
    if unsafe { (d.context)(&mut ctx) } != 0 || ctx.is_null() {
        return Err(HIPBLAS_STATUS_NOT_INITIALIZED);
    }
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    let loaded = loaded.get_or_insert_with(HashMap::new);
    if let Some(k) = loaded.get(&(ctx as usize)) {
        return Ok(*k);
    }
    let text = CString::new(ptx()).map_err(|_| HIPBLAS_STATUS_INTERNAL_ERROR)?;
    let mut module = std::ptr::null_mut();
    // SAFETY: PTX text, which the driver compiles into the current context.
    if unsafe { (d.load)(&mut module, text.as_ptr().cast()) } != 0 {
        return Err(HIPBLAS_STATUS_INTERNAL_ERROR);
    }
    let function = |name: &std::ffi::CStr| {
        let mut f = std::ptr::null_mut();
        // SAFETY: a function of the module just loaded.
        match unsafe { (d.function)(&mut f, module, name.as_ptr()) } {
            0 => Ok(f as usize),
            _ => Err(HIPBLAS_STATUS_INTERNAL_ERROR),
        }
    };
    let k = Kernels { softmax: function(c"softmax")?, layer_norm: function(c"layer_norm")?, amax: function(c"amax")? };
    loaded.insert(ctx as usize, k);
    Ok(k)
}

/// Launches `f` on `grid` blocks with the parameters `params` (pointers to each value).
unsafe fn launch(f: usize, grid: u32, stream: hipStream_t, params: &mut [*mut c_void]) -> u32 {
    let Some(d) = driver() else { return HIPBLAS_STATUS_NOT_INITIALIZED };
    // SAFETY: a kernel of this module with its parameters; the stream is CUDA's, as libamdhip64 passes it.
    let r = unsafe {
        (d.launch)(
            f as *mut c_void,
            grid,
            1,
            1,
            BLOCK,
            1,
            1,
            0,
            stream.cast(),
            params.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    if r == 0 { HIPBLAS_STATUS_SUCCESS } else { HIPBLAS_STATUS_EXECUTION_FAILED }
}

/// A pointer to a parameter value.
fn arg<T>(v: &T) -> *mut c_void {
    std::ptr::from_ref(v).cast_mut().cast()
}

pub unsafe fn hipblasltExtSoftmax(
    datatype: hipDataType::Type,
    m: u32,
    n: u32,
    dim: u32,
    output: *mut c_void,
    input: *mut c_void,
    stream: hipStream_t,
) -> hipblasStatus_t::Type {
    if datatype != HIP_R_32F || dim != 1 {
        return HIPBLAS_STATUS_NOT_SUPPORTED;
    }
    if n > 256 || output.is_null() || input.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    if m == 0 || n == 0 {
        return HIPBLAS_STATUS_SUCCESS;
    }
    let k = match kernels() {
        Ok(k) => k,
        Err(s) => return s,
    };
    // SAFETY: the kernel's parameters: the caller's tensors of m rows of n.
    unsafe { launch(k.softmax, m, stream, &mut [arg(&output), arg(&input), arg(&n)]) }
}

pub unsafe fn hipblasltExtLayerNorm(
    datatype: hipDataType::Type,
    output: *mut c_void,
    mean: *mut c_void,
    invvar: *mut c_void,
    input: *mut c_void,
    m: u32,
    n: u32,
    eps: f32,
    gamma: *mut c_void,
    beta: *mut c_void,
    stream: hipStream_t,
) -> hipblasStatus_t::Type {
    if datatype != HIP_R_32F {
        return HIPBLAS_STATUS_NOT_SUPPORTED;
    }
    if m > 4096 || m == 0 || n == 0 || output.is_null() || input.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let k = match kernels() {
        Ok(k) => k,
        Err(s) => return s,
    };
    let params =
        &mut [arg(&output), arg(&mean), arg(&invvar), arg(&input), arg(&gamma), arg(&beta), arg(&n), arg(&eps)];
    // SAFETY: the kernel's parameters: the caller's tensors of m rows of n, and vectors of m (statistics) and n.
    unsafe { launch(k.layer_norm, m, stream, params) }
}

pub unsafe fn hipblasltExtAMax(
    datatype: hipDataType::Type,
    out_datatype: hipDataType::Type,
    output: *mut c_void,
    input: *mut c_void,
    m: u32,
    n: u32,
    stream: hipStream_t,
) -> hipblasStatus_t::Type {
    let half = |t| match t {
        HIP_R_32F => Some(0u32),
        HIP_R_16F => Some(1u32),
        _ => None,
    };
    let (Some(in_half), Some(out_half)) = (half(datatype), half(out_datatype)) else {
        return HIPBLAS_STATUS_NOT_SUPPORTED;
    };
    if m == 0 || n == 0 || output.is_null() || input.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let k = match kernels() {
        Ok(k) => k,
        Err(s) => return s,
    };
    let count = u64::from(m) * u64::from(n);
    // SAFETY: the kernel's parameters: the caller's tensor of m * n and its one-element output.
    unsafe { launch(k.amax, 1, stream, &mut [arg(&output), arg(&input), arg(&count), arg(&in_half), arg(&out_half)]) }
}
