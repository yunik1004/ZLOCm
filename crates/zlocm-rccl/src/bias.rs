//! RCCL's all-reduce with bias over NCCL: NCCL's all-reduce, then `recvbuff[i] = op(acc[i], recvbuff[i])` on the
//! same stream, as RCCL's kernels combine the bias with the reduced value when they store it (`prims_ll.h`,
//! `reduceCopy<useAcc>`: `applyReduce(redOp, acc, data)`). Average and pre-multiplied sums reduce by adding, so
//! their bias is added. The bias kernels are PTX this writes, loaded once into each context that runs them.
//! Inside a group the kernels wait for the outermost `ncclGroupEnd`, which is when NCCL enqueues the collectives.

use crate::{Stream, ncclComm_t, ncclResult_t, result};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_int, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUcontext, CUfunction, driver};

const BLOCK: u32 = 256;

/// A bias to apply once its all-reduce is on the stream.
#[derive(Clone, Copy)]
pub struct Bias {
    pub recv: *mut c_void,
    pub acc: *const c_void,
    pub count: usize,
    pub datatype: c_int,
    pub op: c_int,
    pub comm: ncclComm_t,
    pub stream: Stream,
    /// The stream's context, where the kernel runs.
    pub ctx: CUcontext,
    /// The bias kernel, resolved in that context (`resolve`) before the all-reduce is enqueued.
    pub kernel: CUfunction,
}

/// How a reduction combines two values: ncclSum, ncclAvg and pre-multiplied sums add.
fn combine(op: c_int) -> &'static str {
    match op {
        1 => "prod",
        2 => "max",
        3 => "min",
        _ => "sum",
    }
}

/// The PTX of the operation `op` (`sum`, `prod`, `max`, `min`) on `%a` and `%x` into `%a`, for a PTX type.
fn arith(op: &str, ty: &str, a: &str, x: &str) -> String {
    let int = ty.starts_with('s') || ty.starts_with('u');
    let rn = if int { "" } else { ".rn" };
    match op {
        "sum" => format!("  add{rn}.{ty} {a}, {a}, {x};\n"),
        "prod" if int => format!("  mul.lo.{ty} {a}, {a}, {x};\n"),
        "prod" => format!("  mul{rn}.{ty} {a}, {a}, {x};\n"),
        _ => format!("  {op}.{ty} {a}, {a}, {x};\n"),
    }
}

/// The kernel body for `ncclDataType_t` `t` and `op`: the bias at `[%rd9]`, the value at `[%rd8]`, stored back
/// there, or None for a type without a kernel here. Narrow integers wrap as RCCL's do (they are stored truncated);
/// half precision computes in it (`__hadd`, `__hmax`), bfloat16 in single precision rounded to nearest even
/// (`hip_bfloat16`'s operators), fp8 in half (sums, RCCL's `hadd` on gfx950) or single precision, converted back
/// saturating to the finite range (`__hip_fp8_e4m3`'s default, `__HIP_SATFINITE`).
fn body(t: c_int, op: &str) -> Option<String> {
    let ints = |ld: &str, st: &str, ty: &str, r: &str| {
        format!("  ld.global.{ld} {r}5, [%rd9];\n  ld.global.{ld} {r}6, [%rd8];\n{}  st.global.{st} [%rd8], {r}5;\n", {
            arith(op, ty, &format!("{r}5"), &format!("{r}6"))
        })
    };
    let fp8 = |kind: &str| {
        let load = |at: &str, h: &str, f: &str| {
            format!(
                "  ld.global.u8 %rs7, [{at}];\n  cvt.rn.f16x2.{kind}x2 %r7, %rs7;\n  mov.b32 {{{h}, %rs8}}, %r7;\n  \
                 cvt.f32.f16 {f}, {h};\n"
            )
        };
        let mut s = load("%rd9", "%rs1", "%f1") + &load("%rd8", "%rs2", "%f2");
        if op == "sum" {
            s += &format!("{}  mov.b32 %r7, {{%rs1, %rs1}};\n  cvt.rn.satfinite.{kind}x2.f16x2 %rs3, %r7;\n", {
                arith("sum", "f16", "%rs1", "%rs2")
            });
        } else {
            s += &arith(op, "f32", "%f1", "%f2");
            s += &format!("  cvt.rn.satfinite.{kind}x2.f32 %rs3, %f1, %f1;\n");
        }
        s + "  st.global.u8 [%rd8], %rs3;\n"
    };
    Some(match t {
        0 => ints("s8", "u8", "s32", "%r"),
        1 => ints("u8", "u8", "u32", "%r"),
        2 => ints("s32", "u32", "s32", "%r"),
        3 => ints("u32", "u32", "u32", "%r"),
        4 => ints("s64", "u64", "s64", "%rd1"),
        5 => ints("u64", "u64", "u64", "%rd1"),
        6 => format!(
            "  ld.global.b16 %rs1, [%rd9];\n  ld.global.b16 %rs2, [%rd8];\n{}  st.global.b16 [%rd8], %rs1;\n",
            { arith(op, "f16", "%rs1", "%rs2") }
        ),
        7 => format!("  ld.global.f32 %f1, [%rd9];\n  ld.global.f32 %f2, [%rd8];\n{}  st.global.f32 [%rd8], %f1;\n", {
            arith(op, "f32", "%f1", "%f2")
        }),
        8 => format!(
            "  ld.global.f64 %fd1, [%rd9];\n  ld.global.f64 %fd2, [%rd8];\n{}  st.global.f64 [%rd8], %fd1;\n",
            { arith(op, "f64", "%fd1", "%fd2") }
        ),
        9 => format!(
            "  ld.global.u16 %r5, [%rd9];\n  ld.global.u16 %r6, [%rd8];\n  shl.b32 %r5, %r5, 16;\n  \
             shl.b32 %r6, %r6, 16;\n  mov.b32 %f1, %r5;\n  mov.b32 %f2, %r6;\n{}  cvt.rn.bf16.f32 %rs1, %f1;\n  \
             st.global.b16 [%rd8], %rs1;\n",
            arith(op, "f32", "%f1", "%f2")
        ),
        10 => fp8("e4m3"),
        11 => fp8("e5m2"),
        _ => return None,
    })
}

/// The kernel's name for type `t` and `op`.
fn name(t: c_int, op: &str) -> String {
    format!("bias_{t}_{op}")
}

/// The PTX module of the kernels of the types in `types`, for `target` (fp8 conversions need PTX 8.1 there).
pub fn ptx(types: std::ops::RangeInclusive<c_int>, target: &str) -> String {
    let version = if target == "sm_89" { "8.1" } else { "7.0" };
    let mut s = format!(".version {version}\n.target {target}\n.address_size 64\n");
    for t in types {
        for op in ["sum", "prod", "max", "min"] {
            let body = body(t, op).expect("every type of the range has kernels");
            let size = crate::element_bytes(t).unwrap_or(1);
            s += &format!(
                "\n.visible .entry {}(.param .u64 dst, .param .u64 acc, .param .u64 n)\n{{\n  .reg .pred %p<2>;\n  \
                 .reg .b16 %rs<9>;\n  .reg .b32 %r<8>;\n  .reg .f32 %f<3>;\n  .reg .f64 %fd<3>;\n  \
                 .reg .b64 %rd<17>;\n  ld.param.u64 %rd1, [dst];\n  ld.param.u64 %rd2, [acc];\n  \
                 ld.param.u64 %rd3, [n];\n  cvta.to.global.u64 %rd1, %rd1;\n  cvta.to.global.u64 %rd2, %rd2;\n  \
                 mov.u32 %r1, %ctaid.x;\n  mov.u32 %r2, %ntid.x;\n  mov.u32 %r3, %tid.x;\n  \
                 mul.wide.u32 %rd4, %r1, %r2;\n  cvt.u64.u32 %rd5, %r3;\n  add.u64 %rd4, %rd4, %rd5;\n  \
                 mov.u32 %r4, %nctaid.x;\n  mul.wide.u32 %rd6, %r4, %r2;\nloop:\n  setp.ge.u64 %p1, %rd4, %rd3;\n  \
                 @%p1 bra done;\n  mul.lo.u64 %rd7, %rd4, {size};\n  add.u64 %rd8, %rd1, %rd7;\n  \
                 add.u64 %rd9, %rd2, %rd7;\n{body}  add.u64 %rd4, %rd4, %rd6;\n  bra loop;\ndone:\n  ret;\n}}\n",
                name(t, op)
            );
        }
    }
    s
}

/// The modules: every type but fp8 for sm_80 (half-precision maximum and bfloat16 conversion), fp8 for sm_89
/// (its conversions), which only GPUs that have them load.
fn module_of(datatype: c_int) -> (usize, std::ops::RangeInclusive<c_int>, &'static str) {
    if datatype >= 10 { (1, 10..=11, "sm_89") } else { (0, 0..=9, "sm_80") }
}

/// The bias kernel for `datatype` and `op` in the current context.
fn kernel(datatype: c_int, op: c_int) -> Result<CUfunction, ncclResult_t> {
    static LOADED: Mutex<Option<HashMap<(usize, usize), usize>>> = Mutex::new(None);
    let d = driver().map_err(|_| result::SYSTEM_ERROR)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: the driver writes the current context.
    if unsafe { (d.cuCtxGetCurrent)(&mut ctx) } != 0 || ctx.is_null() {
        return Err(result::INVALID_USAGE);
    }
    let (which, types, target) = module_of(datatype);
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    let loaded = loaded.get_or_insert_with(HashMap::new);
    let module = match loaded.get(&(ctx as usize, which)) {
        Some(&m) => m,
        None => {
            let text = CString::new(ptx(types, target)).map_err(|_| result::INTERNAL_ERROR)?;
            let mut module = std::ptr::null_mut();
            // SAFETY: PTX text, which the driver compiles into the current context.
            let r = unsafe {
                (d.cuModuleLoadDataEx)(&mut module, text.as_ptr().cast(), 0, std::ptr::null_mut(), std::ptr::null_mut())
            };
            if r != 0 {
                zlocm_entry::warn_once(&format!("librccl: this GPU cannot run the bias kernels of {target} ({r})"));
                return Err(result::INVALID_USAGE);
            }
            loaded.insert((ctx as usize, which), module as usize);
            module as usize
        }
    };
    let name = CString::new(name(datatype, combine(op))).map_err(|_| result::INTERNAL_ERROR)?;
    let mut f = std::ptr::null_mut();
    // SAFETY: a function of a module loaded into this context.
    match unsafe { (d.cuModuleGetFunction)(&mut f, module as *mut c_void, name.as_ptr()) } {
        0 => Ok(f),
        _ => Err(result::INTERNAL_ERROR),
    }
}

/// The context `stream` belongs to (the current one for the null stream).
pub(crate) fn context_of(stream: Stream) -> Result<CUcontext, ncclResult_t> {
    let d = driver().map_err(|_| result::SYSTEM_ERROR)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: the caller's stream, a CUDA stream under zlocm; the driver writes its context.
    match unsafe { (d.cuStreamGetCtx)(stream, &mut ctx) } {
        0 => Ok(ctx),
        _ => Err(result::INVALID_ARGUMENT),
    }
}

/// The bias kernel for `datatype` and `op` in context `ctx`, loaded if it is not yet: before the all-reduce, so
/// that a failure leaves nothing enqueued and no module loads while the collective runs. Types outside RCCL's are
/// an invalid argument, as NCCL answers them.
pub(crate) fn resolve(ctx: CUcontext, datatype: c_int, op: c_int) -> Result<CUfunction, ncclResult_t> {
    if !(0..=11).contains(&datatype) {
        return Err(result::INVALID_ARGUMENT);
    }
    let d = driver().map_err(|_| result::SYSTEM_ERROR)?;
    // SAFETY: the stream's context, made current for the load and popped after it.
    if unsafe { (d.cuCtxPushCurrent_v2)(ctx) } != 0 {
        return Err(result::INTERNAL_ERROR);
    }
    let f = kernel(datatype, op);
    let mut popped = std::ptr::null_mut();
    // SAFETY: pops the context pushed above.
    unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
    f
}

/// Waits while `comm`'s operations are in progress (a nonblocking communicator's), as NCCL asks before using
/// what they enqueue: its asynchronous error then.
fn settle(comm: ncclComm_t) -> ncclResult_t {
    loop {
        let mut e = result::SUCCESS;
        // SAFETY: the caller's communicator; the error is written.
        let r = unsafe { crate::ncclCommGetAsyncError(comm, &mut e) };
        if r != result::SUCCESS {
            return r;
        }
        if e != result::IN_PROGRESS {
            return e;
        }
        std::thread::yield_now();
    }
}

impl Bias {
    /// Launches the bias kernel on the stream, in its context, once the communicator's operations are enqueued.
    ///
    /// # Safety
    /// The buffers hold `count` elements of `datatype` on the stream's device, as the API requires.
    pub unsafe fn launch(&self, in_progress: bool) -> ncclResult_t {
        if in_progress {
            let r = settle(self.comm);
            if r != result::SUCCESS {
                return r;
            }
        }
        if self.count == 0 {
            return result::SUCCESS;
        }
        let Ok(d) = driver() else { return result::SYSTEM_ERROR };
        // SAFETY: a context the stream belongs to, made current for the launch and popped after it.
        if unsafe { (d.cuCtxPushCurrent_v2)(self.ctx) } != 0 {
            return result::INTERNAL_ERROR;
        }
        let (dst, acc, n) = (self.recv as u64, self.acc as u64, self.count as u64);
        let params = &mut [&raw const dst, &raw const acc, &raw const n].map(|p| p.cast_mut().cast());
        let grid = self.count.div_ceil(BLOCK as usize).min(65535) as u32;
        // SAFETY: the kernel's parameters: the caller's buffers of `n` elements; the stream is CUDA's.
        let launched = unsafe {
            (d.cuLaunchKernel)(
                self.kernel,
                grid,
                1,
                1,
                BLOCK,
                1,
                1,
                0,
                self.stream,
                params.as_mut_ptr(),
                std::ptr::null_mut(),
            )
        };
        let r = if launched == 0 { result::SUCCESS } else { result::INTERNAL_ERROR };
        let mut popped = std::ptr::null_mut();
        // SAFETY: pops the context pushed above.
        unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
        r
    }
}

thread_local! {
    /// This thread's group depth and the biases waiting for its end (NCCL's groups are per thread).
    static GROUP: RefCell<(u32, Vec<Bias>)> = const { RefCell::new((0, Vec::new())) };
}

/// Notes a `ncclGroupStart` that succeeded.
pub fn group_started() {
    GROUP.with_borrow_mut(|g| g.0 += 1);
}

/// One group fewer; at the outermost, the biases that waited for it.
fn group_closed() -> Vec<Bias> {
    GROUP.with_borrow_mut(|g| {
        g.0 = g.0.saturating_sub(1);
        if g.0 == 0 { std::mem::take(&mut g.1) } else { Vec::new() }
    })
}

/// Notes a `ncclGroupEnd` that returned `r`: at the outermost, every waiting bias is launched if the group's
/// collectives were enqueued (or are being, `IN_PROGRESS`), else dropped. Returns the first launch failure, else `r`.
pub fn group_ended(r: ncclResult_t) -> ncclResult_t {
    let pending = group_closed();
    if r != result::SUCCESS && r != result::IN_PROGRESS {
        return r;
    }
    let mut first = result::SUCCESS;
    for b in pending {
        // SAFETY: the buffers were the caller's of `ncclAllReduceWithBias`, valid until its work is done.
        let launched = unsafe { b.launch(r == result::IN_PROGRESS) };
        if first == result::SUCCESS {
            first = launched;
        }
    }
    if first != result::SUCCESS { first } else { r }
}

/// Notes a `ncclGroupSimulateEnd` that returned `r`: it ends the group as `ncclGroupEnd` does but runs nothing, so
/// at the outermost the waiting biases are dropped. NCCL lowers its depth before any check that fails (a group
/// error, a `simInfo` not initialized), so the group is closed whatever `r` is; outside a group NCCL changes
/// nothing, and neither does the closing at depth 0.
pub fn group_simulated(r: ncclResult_t) -> ncclResult_t {
    drop(group_closed());
    r
}

/// This thread's group depth and number of waiting biases.
pub fn group_state() -> (u32, usize) {
    GROUP.with_borrow(|g| (g.0, g.1.len()))
}

/// Applies `b` after its all-reduce, which returned `r`: now outside a group, at the group's end inside one.
///
/// # Safety
/// As `Bias::launch`.
pub unsafe fn after(b: Bias, r: ncclResult_t) -> ncclResult_t {
    if r != result::SUCCESS && r != result::IN_PROGRESS {
        return r;
    }
    let grouped = GROUP.with_borrow_mut(|g| {
        if g.0 > 0 {
            g.1.push(b);
        }
        g.0 > 0
    });
    if grouped {
        return r;
    }
    // SAFETY: as the caller promises.
    let launched = unsafe { b.launch(r == result::IN_PROGRESS) };
    if launched != result::SUCCESS { launched } else { result::SUCCESS }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rccl/bias.rs"]
mod tests;
