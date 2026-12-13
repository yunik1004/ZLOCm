//! RCCL's all-reduce with bias over NCCL: NCCL's all-reduce, then `recvbuff[i] = op(recvbuff[i], acc[i])` on the
//! same stream. RCCL's kernels combine the reduced value with the bias as they store it, after the post-operation
//! (`reduceCopyPacksWithBias`, `src/device/common_kernel.h:420-600`: `applyReduce(redFn, acc, bias)` once
//! `applyPostOp` has run), so an average is divided before its bias is added and a pre-multiplied sum adds the
//! bias unscaled: both reduce by adding. The bias kernels are PTX this writes (fp8's are `fp8`'s reductions),
//! loaded once into each context that runs them. The fp8 reductions NCCL refuses (`fp8`) wait for the group's end
//! the same way, as kernels after their collective. Inside a group the kernels wait for the outermost `ncclGroupEnd`, which is when NCCL enqueues the
//! collectives; a nonblocking communicator's wait until the program sees its operations enqueued
//! (`ncclCommGetAsyncError` no longer in progress), so no call waits for NCCL.

use crate::{Stream, ncclComm_t, ncclResult_t, result};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_int, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUcontext, CUfunction, driver};

const BLOCK: u32 = 256;

/// A kernel to run once its collective is on the stream: a bias (`dst, acc, n`, or `fp8`'s parameters for fp8)
/// or `fp8`'s reduction of the ranks' slices.
#[derive(Clone, Copy)]
pub struct Bias {
    /// The kernel's parameters, the first `nparams` of them.
    pub params: [u64; 8],
    pub nparams: usize,
    /// The number of elements, by which the grid is sized (nothing runs for none).
    pub count: usize,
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

/// The kernel body for `ncclDataType_t` `t` and `op`: the value at `[%rd8]` combined with the bias at `[%rd9]`
/// (in that order, as RCCL's `applyReduce`), stored back at `[%rd8]`, or None for a type without a kernel here
/// (fp8's are `fp8`'s). Narrow integers wrap as RCCL's do (they are stored truncated); half precision computes in
/// it (`__hadd`, `__hmax`), bfloat16 in single precision rounded to nearest even (`hip_bfloat16`'s operators).
fn body(t: c_int, op: &str) -> Option<String> {
    let ints = |ld: &str, st: &str, ty: &str, r: &str| {
        format!("  ld.global.{ld} {r}5, [%rd8];\n  ld.global.{ld} {r}6, [%rd9];\n{}  st.global.{st} [%rd8], {r}5;\n", {
            arith(op, ty, &format!("{r}5"), &format!("{r}6"))
        })
    };
    Some(match t {
        0 => ints("s8", "u8", "s32", "%r"),
        1 => ints("u8", "u8", "u32", "%r"),
        2 => ints("s32", "u32", "s32", "%r"),
        3 => ints("u32", "u32", "u32", "%r"),
        4 => ints("s64", "u64", "s64", "%rd1"),
        5 => ints("u64", "u64", "u64", "%rd1"),
        6 => format!(
            "  ld.global.b16 %rs1, [%rd8];\n  ld.global.b16 %rs2, [%rd9];\n{}  st.global.b16 [%rd8], %rs1;\n",
            { arith(op, "f16", "%rs1", "%rs2") }
        ),
        7 => format!("  ld.global.f32 %f1, [%rd8];\n  ld.global.f32 %f2, [%rd9];\n{}  st.global.f32 [%rd8], %f1;\n", {
            arith(op, "f32", "%f1", "%f2")
        }),
        8 => format!(
            "  ld.global.f64 %fd1, [%rd8];\n  ld.global.f64 %fd2, [%rd9];\n{}  st.global.f64 [%rd8], %fd1;\n",
            { arith(op, "f64", "%fd1", "%fd2") }
        ),
        9 => format!(
            "  ld.global.u16 %r5, [%rd8];\n  ld.global.u16 %r6, [%rd9];\n  shl.b32 %r5, %r5, 16;\n  \
             shl.b32 %r6, %r6, 16;\n  mov.b32 %f1, %r5;\n  mov.b32 %f2, %r6;\n{}  cvt.rn.bf16.f32 %rs1, %f1;\n  \
             st.global.b16 [%rd8], %rs1;\n",
            arith(op, "f32", "%f1", "%f2")
        ),
        _ => return None,
    })
}

/// The kernel's name for type `t` and `op`.
fn name(t: c_int, op: &str) -> String {
    format!("bias_{t}_{op}")
}

/// The PTX module of the kernels of the types in `types` (fp8's aside), for `target`.
pub fn ptx(types: std::ops::RangeInclusive<c_int>, target: &str) -> String {
    let mut s = format!(".version 7.0\n.target {target}\n.address_size 64\n");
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

/// The bias kernel for `datatype` and `op` in the current context (for fp8 `fp8`'s reduction, `combine(op)`
/// naming its operation).
pub(crate) fn kernel(datatype: c_int, op: c_int) -> Result<CUfunction, ncclResult_t> {
    let name = if datatype >= 10 { crate::fp8::name(datatype, combine(op)) } else { name(datatype, combine(op)) };
    kernel_named(datatype, &name, false)
}

fn kernel_named(datatype: c_int, name: &str, one_rank: bool) -> Result<CUfunction, ncclResult_t> {
    static LOADED: Mutex<Option<HashMap<(usize, usize), usize>>> = Mutex::new(None);
    let d = driver().map_err(|_| result::SYSTEM_ERROR)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: the driver writes the current context.
    if unsafe { (d.cuCtxGetCurrent)(&mut ctx) } != 0 || ctx.is_null() {
        return Err(result::INVALID_USAGE);
    }
    let fp8 = datatype >= 10;
    let which = usize::from(fp8) + 2 * usize::from(one_rank);
    let target = if fp8 { "sm_70" } else { "sm_80" };
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    let loaded = loaded.get_or_insert_with(HashMap::new);
    let module = match loaded.get(&(ctx as usize, which)) {
        Some(&m) => m,
        None => {
            let text = if one_rank {
                crate::one_rank::ptx(fp8, target)
            } else if fp8 {
                crate::fp8::ptx()
            } else {
                ptx(0..=9, target)
            };
            let text = CString::new(text).map_err(|_| result::INTERNAL_ERROR)?;
            let mut module = std::ptr::null_mut();
            // SAFETY: PTX text, which the driver compiles into the current context.
            let r = unsafe {
                (d.cuModuleLoadDataEx)(&mut module, text.as_ptr().cast(), 0, std::ptr::null_mut(), std::ptr::null_mut())
            };
            if r != 0 {
                zlocm_entry::warn_once(&format!("librccl: loading {name} for {target} failed ({r})"));
                return Err(result::INVALID_USAGE);
            }
            loaded.insert((ctx as usize, which), module as usize);
            module as usize
        }
    };
    let name = CString::new(name).map_err(|_| result::INTERNAL_ERROR)?;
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
    resolve_in(ctx, || kernel(datatype, op))
}

pub(crate) fn resolve_one_rank(ctx: CUcontext, datatype: c_int, name: &str) -> Result<CUfunction, ncclResult_t> {
    resolve_in(ctx, || kernel_named(datatype, name, true))
}

fn resolve_in(
    ctx: CUcontext,
    load: impl FnOnce() -> Result<CUfunction, ncclResult_t>,
) -> Result<CUfunction, ncclResult_t> {
    let d = driver().map_err(|_| result::SYSTEM_ERROR)?;
    // SAFETY: the stream's context, made current for the load and popped after it.
    if unsafe { (d.cuCtxPushCurrent_v2)(ctx) } != 0 {
        return Err(result::INTERNAL_ERROR);
    }
    let f = load();
    let mut popped = std::ptr::null_mut();
    // SAFETY: pops the context pushed above.
    unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
    f
}

impl Bias {
    /// Launches the bias kernel on the stream, in its context, once the all-reduce is enqueued there.
    ///
    /// # Safety
    /// The buffers hold `count` elements of `datatype` on the stream's device, as the API requires.
    pub unsafe fn launch(&self) -> ncclResult_t {
        if self.count == 0 {
            return result::SUCCESS;
        }
        let Ok(d) = driver() else { return result::SYSTEM_ERROR };
        // SAFETY: a context the stream belongs to, made current for the launch and popped after it.
        if unsafe { (d.cuCtxPushCurrent_v2)(self.ctx) } != 0 {
            return result::INTERNAL_ERROR;
        }
        let mut params: Vec<*mut c_void> =
            self.params[..self.nparams].iter().map(|p| (p as *const u64).cast_mut().cast()).collect();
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

/// Joins `acc` into `recv` by `op` on `stream` at once, the bias kernel of `datatype` (`fp8`'s for fp8): what an
/// all-reduce with bias runs after its all-reduce.
///
/// # Safety
/// `recv` and `acc` hold `count` elements of `datatype` on the stream's device.
pub unsafe fn apply(
    recv: *mut c_void,
    acc: *const c_void,
    count: usize,
    datatype: c_int,
    op: c_int,
    stream: Stream,
) -> ncclResult_t {
    let (ctx, kernel) = match context_of(stream).and_then(|c| Ok((c, resolve(c, datatype, op)?))) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (params, nparams) = if datatype >= 10 {
        ([recv as u64, acc as u64, 0, 1, count as u64, 1, 0, 0], 8)
    } else {
        ([recv as u64, acc as u64, count as u64, 0, 0, 0, 0, 0], 3)
    };
    let b = Bias { params, nparams, count, comm: std::ptr::null_mut(), stream, ctx, kernel };
    // SAFETY: as the caller promises.
    unsafe { b.launch() }
}

thread_local! {
    /// This thread's group depth and the biases waiting for its end (NCCL's groups are per thread).
    static GROUP: RefCell<(u32, Vec<Bias>)> = const { RefCell::new((0, Vec::new())) };
    /// A communicator this thread's open group used, and the error RCCL would find at its end (`fail_group`).
    static NOTES: RefCell<(usize, Option<ncclResult_t>)> = const { RefCell::new((0, None)) };
}

/// Notes that the open group, if any, has an operation on `comm`.
pub fn note_comm(comm: ncclComm_t) {
    if GROUP.with_borrow(|g| g.0 > 0) && !comm.is_null() {
        NOTES.with_borrow_mut(|n| n.0 = comm as usize);
    }
}

/// A communicator the open group used, if any.
pub fn group_comm() -> Option<ncclComm_t> {
    NOTES.with_borrow(|n| (n.0 != 0).then_some(n.0 as ncclComm_t))
}

/// Makes the open group's end return `r` (the first such error), as RCCL's checks at the end of a group do.
pub fn fail_group(r: ncclResult_t) {
    NOTES.with_borrow_mut(|n| {
        n.1.get_or_insert(r);
    });
}

/// A bias waiting for its nonblocking communicator, which may be polled from any thread.
struct Waiting(Bias);

// SAFETY: the pointers are device addresses and CUDA handles, which any thread may use.
unsafe impl Send for Waiting {}

/// The biases of all-reduces a nonblocking communicator is still enqueuing, by communicator.
static WAITING: Mutex<Vec<(usize, Waiting)>> = Mutex::new(Vec::new());

/// Keeps `b` until its communicator's operations are enqueued (`settled`).
fn wait(b: Bias) {
    WAITING.lock().unwrap_or_else(|e| e.into_inner()).push((b.comm as usize, Waiting(b)));
}

/// Takes the biases waiting for `comm`.
fn take(comm: ncclComm_t) -> Vec<Bias> {
    let mut waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    let (mine, rest) = std::mem::take(&mut *waiting).into_iter().partition(|(c, _)| *c == comm as usize);
    *waiting = rest;
    mine.into_iter().map(|(_, w)| w.0).collect::<Vec<_>>()
}

/// Launches `biases` in order: the first failure, else success.
///
/// # Safety
/// As `Bias::launch`, for each.
unsafe fn launch_all(biases: Vec<Bias>) -> ncclResult_t {
    let mut first = result::SUCCESS;
    for b in biases {
        // SAFETY: the caller's.
        let r = unsafe { b.launch() };
        if first == result::SUCCESS {
            first = r;
        }
    }
    first
}

/// `comm`'s asynchronous state `state` as the program polls it: once its operations are enqueued (success), the
/// waiting biases are launched behind them, and a launch failure is the state; a failure drops them.
pub fn settled(comm: ncclComm_t, state: ncclResult_t) -> ncclResult_t {
    match state {
        result::IN_PROGRESS => state,
        // SAFETY: the buffers were the caller's of `ncclAllReduceWithBias`, valid until its work is done.
        result::SUCCESS => unsafe { launch_all(take(comm)) },
        _ => {
            drop(take(comm));
            state
        }
    }
}

/// Polls `comm` once if biases wait for it, as `settled`: `IN_PROGRESS` while NCCL still enqueues.
///
/// # Safety
/// `comm` is a communicator NCCL made, not yet destroyed.
pub unsafe fn flush(comm: ncclComm_t) -> ncclResult_t {
    let waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(c, _)| *c == comm as usize);
    if !waiting {
        return result::SUCCESS;
    }
    let mut state = result::SUCCESS;
    // SAFETY: the caller's communicator; the state is written.
    let r = unsafe { crate::async_error(comm, &mut state) };
    if r != result::SUCCESS {
        return r;
    }
    settled(comm, state)
}

/// Drops the biases waiting for `comm` (destroyed or aborted).
pub fn forget(comm: ncclComm_t) {
    drop(take(comm));
}

/// The number of biases waiting for `comm`.
pub fn waiting(comm: ncclComm_t) -> usize {
    WAITING.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(c, _)| *c == comm as usize).count()
}

/// Notes a `ncclGroupStart` that succeeded.
pub fn group_started() {
    GROUP.with_borrow_mut(|g| g.0 += 1);
}

/// One group fewer; at the outermost, the biases that waited for it and the error noted for its end.
fn group_closed() -> (Vec<Bias>, Option<ncclResult_t>) {
    let pending = GROUP.with_borrow_mut(|g| {
        let was = g.0;
        g.0 = g.0.saturating_sub(1);
        (g.0 == 0 && was > 0).then(|| std::mem::take(&mut g.1))
    });
    match pending {
        Some(pending) => (pending, NOTES.with_borrow_mut(std::mem::take).1),
        None => (Vec::new(), None),
    }
}

/// Notes a `ncclGroupEnd` that returned `r`: at the outermost, every waiting bias is launched if the group's
/// collectives were enqueued, kept for its communicator if they are being (`IN_PROGRESS`, nonblocking), else
/// dropped. Returns the first launch failure, else `r`; at the outermost, an error noted for its end
/// (`fail_group`) instead, NCCL's group having been made to fail with it (unless it failed earlier).
pub fn group_ended(r: ncclResult_t) -> ncclResult_t {
    let (pending, failed) = group_closed();
    if let Some(failed) = failed {
        return if r == result::SUCCESS || r == result::INVALID_ARGUMENT { failed } else { r };
    }
    match r {
        result::SUCCESS => {
            // SAFETY: the buffers were the caller's of `ncclAllReduceWithBias`, valid until its work is done.
            let launched = unsafe { launch_all(pending) };
            if launched != result::SUCCESS { launched } else { r }
        }
        result::IN_PROGRESS => {
            pending.into_iter().for_each(wait);
            r
        }
        _ => r,
    }
}

/// Notes a `ncclGroupSimulateEnd` that returned `r`: it ends the group as `ncclGroupEnd` does but runs nothing, so
/// at the outermost the waiting biases are dropped. NCCL lowers its depth before any check that fails (a group
/// error, a `simInfo` not initialized), so the group is closed whatever `r` is; outside a group NCCL changes
/// nothing, and neither does the closing at depth 0.
pub fn group_simulated(r: ncclResult_t) -> ncclResult_t {
    let (_, failed) = group_closed();
    match failed {
        Some(failed) if r == result::SUCCESS || r == result::INVALID_ARGUMENT => failed,
        _ => r,
    }
}

/// This thread's group depth and number of waiting biases.
pub fn group_state() -> (u32, usize) {
    GROUP.with_borrow(|g| (g.0, g.1.len()))
}

/// Applies `b` after its all-reduce, which returned `r`: at once outside a group, at the group's end inside one,
/// and once its nonblocking communicator has enqueued it when it is in progress.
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
    if r == result::IN_PROGRESS {
        wait(b);
        return r;
    }
    // SAFETY: as the caller promises.
    unsafe { b.launch() }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rccl/bias.rs"]
mod tests;
