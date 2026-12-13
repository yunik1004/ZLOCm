//! Stream waits on a value that CUDA's `cuStreamWaitValue` cannot express: a mask on an equality or a nor, and any
//! greater-or-equal, which CUDA compares cyclically (`(int32_t)(*addr - value) >= 0`) where AMD's runtime compares
//! unsigned. As AMD's runtime does by default (`__amd_streamOpsWait`, a one-work-item blit kernel), a kernel of one
//! thread polls the value until the condition holds: `x = *ptr & mask`, then Gte `x >= value`, Eq `x == value`,
//! And `(x & value) != 0`, Nor `((x | value) & mask) != mask`. CUDA's waits and writes also refuse managed memory
//! (hipMallocManaged's, and hipHostMalloc's coherent memory), which AMD's take. The write kernels fence at system
//! scope, then store or add an operand to the word atomically.

use super::ctx::{self, cu, tri};
use std::collections::HashMap;
use std::ffi::{CString, c_int, c_uint, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUdeviceptr, CUfunction, Driver, pointer_attr};
use zlocm_hip_sys::*;

/// The polling kernels `wait32` and `wait64` (pointer, value, mask, condition).
fn ptx() -> String {
    let mut s = String::from(".version 7.0\n.target sm_70\n.address_size 64\n");
    for (bits, r) in [(32, "r"), (64, "rd")] {
        s += &format!(
            "\n.visible .entry wait{bits}(.param .u64 p, .param .u{bits} v, .param .u{bits} m, .param .u32 op)\n{{\n  \
             .reg .pred %p<4>;\n  .reg .b32 %o;\n  .reg .b64 %a;\n  .reg .b{bits} %{r}<8>;\n  \
             ld.param.u64 %a, [p];\n  ld.param.u{bits} %{r}1, [v];\n  ld.param.u{bits} %{r}2, [m];\n  \
             ld.param.u32 %o, [op];\n  cvta.to.global.u64 %a, %a;\npoll:\n  ld.relaxed.sys.global.u{bits} %{r}3, [%a];\n  \
             and.b{bits} %{r}3, %{r}3, %{r}2;\n  setp.ge.u{bits} %p1, %{r}3, %{r}1;\n  setp.eq.u32 %p2, %o, 1;\n  \
             @%p2 setp.eq.u{bits} %p1, %{r}3, %{r}1;\n  setp.eq.u32 %p2, %o, 2;\n  and.b{bits} %{r}4, %{r}3, %{r}1;\n  \
             @%p2 setp.ne.u{bits} %p1, %{r}4, 0;\n  setp.eq.u32 %p2, %o, 3;\n  or.b{bits} %{r}5, %{r}3, %{r}1;\n  \
             and.b{bits} %{r}5, %{r}5, %{r}2;\n  @%p2 setp.ne.u{bits} %p1, %{r}5, %{r}2;\n  @%p1 bra done;\n  \
             nanosleep.u32 1000;\n  bra poll;\ndone:\n  fence.sc.sys;\n  ret;\n}}\n"
        );
    }
    for (bits, r) in [(32, "r"), (64, "rd")] {
        s += &format!(
            "\n.visible .entry write{bits}(.param .u64 p, .param .u{bits} v, .param .u32 add)\n{{\n  \
             .reg .pred %atomic;\n  .reg .b32 %op;\n  .reg .b64 %a;\n  .reg .b{bits} %{r}1;\n  \
             ld.param.u64 %a, [p];\n  ld.param.u{bits} %{r}1, [v];\n  ld.param.u32 %op, [add];\n  \
             cvta.to.global.u64 %a, %a;\n  setp.ne.u32 %atomic, %op, 0;\n  fence.sc.sys;\n  \
             @%atomic red.relaxed.sys.global.add.u{bits} [%a], %{r}1;\n  \
             @!%atomic st.relaxed.sys.global.u{bits} [%a], %{r}1;\n  ret;\n}}\n"
        );
    }
    s += BATCH;
    s
}

/// Operations a batch kernel takes at once: 24 bytes each (type, flags, address, value) in its 4 KiB of parameters.
pub const BATCH_OPS: usize = 160;

/// `batch(ops, n)`: a batch of stream memory operations in order, on one thread: waits poll as `wait32` / `wait64`
/// (the flags' condition, no mask), writes fence at system scope and store.
const BATCH: &str = r"
.visible .entry batch(.param .align 8 .b8 ops[3840], .param .u32 n)
{
  .reg .pred %p<4>;
  .reg .b32 %k, %f, %i, %n, %x32, %v32;
  .reg .b64 %base, %o, %a, %v, %x, %t, %full;
  mov.u64 %base, ops;
  ld.param.u32 %n, [n];
  mov.u32 %i, 0;
next:
  setp.ge.u32 %p1, %i, %n;
  @%p1 bra end;
  mul.wide.u32 %o, %i, 24;
  add.u64 %o, %base, %o;
  ld.param.u32 %k, [%o];
  ld.param.u32 %f, [%o+4];
  ld.param.u64 %a, [%o+8];
  ld.param.u64 %v, [%o+16];
  add.u32 %i, %i, 1;
  cvta.to.global.u64 %a, %a;
  setp.eq.u32 %p1, %k, 2;
  @%p1 bra w32;
  setp.eq.u32 %p1, %k, 5;
  @%p1 bra w64;
  setp.eq.u32 %p1, %k, 1;
  @%p1 bra p32;
  setp.eq.u32 %p1, %k, 4;
  @%p1 bra p64;
  bra next;
w32:
  fence.sc.sys;
  cvt.u32.u64 %v32, %v;
  st.relaxed.sys.global.u32 [%a], %v32;
  bra next;
w64:
  fence.sc.sys;
  st.relaxed.sys.global.u64 [%a], %v;
  bra next;
p32:
  and.b64 %v, %v, 0xffffffff;
  mov.u64 %full, 0xffffffff;
  ld.relaxed.sys.global.u32 %x32, [%a];
  cvt.u64.u32 %x, %x32;
  bra cmp;
p64:
  mov.u64 %full, 0xffffffffffffffff;
  ld.relaxed.sys.global.u64 %x, [%a];
cmp:
  setp.ge.u64 %p2, %x, %v;
  setp.eq.u32 %p3, %f, 1;
  @%p3 setp.eq.u64 %p2, %x, %v;
  setp.eq.u32 %p3, %f, 2;
  and.b64 %t, %x, %v;
  @%p3 setp.ne.u64 %p2, %t, 0;
  setp.eq.u32 %p3, %f, 3;
  or.b64 %t, %x, %v;
  @%p3 setp.ne.u64 %p2, %t, %full;
  @%p2 bra waited;
  nanosleep.u32 1000;
  setp.eq.u32 %p1, %k, 1;
  @%p1 bra p32;
  bra p64;
waited:
  fence.sc.sys;
  bra next;
end:
  ret;
}
";

/// Enqueues the batch kernel on `stream` for `ops` (at most `BATCH_OPS`, each type, flags, address, value).
///
/// # Safety
/// Each address is device-accessible memory holding its value for as long as the batch is enqueued.
pub unsafe fn batch(stream: hipStream_t, ops: &[(u32, u32, u64, u64)]) -> hipError_t {
    let d = tri!(ctx::bind());
    let f = tri!(all_kernels(d));
    let mut words = [0u64; BATCH_OPS * 3];
    for (i, &(kind, flags, address, value)) in ops.iter().enumerate() {
        words[3 * i] = kind as u64 | (flags as u64) << 32;
        words[3 * i + 1] = address;
        words[3 * i + 2] = value;
    }
    let n = ops.len() as u32;
    let mut params: [*mut c_void; 2] = [words.as_mut_ptr().cast(), (&raw const n).cast_mut().cast()];
    // SAFETY: the kernel's parameters, read at the launch; one thread on the caller's stream.
    cu!((d.cuLaunchKernel)(f[4], 1, 1, 1, 1, 1, 1, 0, stream.cast(), params.as_mut_ptr(), std::ptr::null_mut()));
    hipSuccess
}

/// The kernels in the current device's context: wait32, wait64, write32, write64, batch.
fn all_kernels(d: &Driver) -> Result<[CUfunction; 5], hipError_t> {
    static LOADED: Mutex<Option<HashMap<c_int, [usize; 5]>>> = Mutex::new(None);
    let mut loaded = LOADED.lock().unwrap();
    let loaded = loaded.get_or_insert_with(HashMap::new);
    let device = ctx::current();
    if let Some(f) = loaded.get(&device) {
        return Ok(f.map(|a| a as CUfunction));
    }
    let text = CString::new(ptx()).unwrap();
    let mut module = std::ptr::null_mut();
    // SAFETY: PTX text, compiled into the device's primary context, which is current; kept for the process.
    ctx::check(unsafe {
        (d.cuModuleLoadDataEx)(&mut module, text.as_ptr().cast(), 0, std::ptr::null_mut(), std::ptr::null_mut())
    })?;
    let function = |name: &std::ffi::CStr| {
        let mut f = std::ptr::null_mut();
        // SAFETY: a function of the module just loaded.
        ctx::check(unsafe { (d.cuModuleGetFunction)(&mut f, module, name.as_ptr()) }).map(|_| f)
    };
    let f =
        [function(c"wait32")?, function(c"wait64")?, function(c"write32")?, function(c"write64")?, function(c"batch")?];
    loaded.insert(device, f.map(|a| a as usize));
    Ok(f)
}

/// Whether CUDA's stream memory operations reach `ptr`: not managed memory.
pub fn cuda_reaches(ptr: *const c_void) -> bool {
    let Ok(d) = ctx::bind() else { return true };
    let mut m: c_uint = 0;
    // SAFETY: a query of a pointer CUDA may not know, into an int.
    let r = unsafe { (d.cuPointerGetAttribute)((&raw mut m).cast(), zlocm_cuda::pointer_attr::IS_MANAGED, ptr as u64) };
    r != 0 || m == 0
}

/// The aligned device address of a word used by a stream kernel, including the device alias of pinned memory.
pub fn address(d: &Driver, ptr: *const c_void, wide: bool) -> Result<CUdeviceptr, hipError_t> {
    let mut address = 0;
    // SAFETY: DEVICE_POINTER returns one CUdeviceptr, including for registered and managed pointers.
    ctx::check(unsafe {
        (d.cuPointerGetAttribute)((&raw mut address).cast(), pointer_attr::DEVICE_POINTER, ptr as u64)
    })?;
    let align = if wide { 8 } else { 4 };
    if address == 0 || address % align != 0 { Err(hipErrorInvalidValue) } else { Ok(address) }
}

/// Enqueues a store or atomic addition after the stream's prior work (32-bit unless `wide`).
///
/// # Safety
/// `ptr` is device-accessible memory holding the value.
pub unsafe fn write(stream: hipStream_t, ptr: *mut c_void, value: u64, wide: bool, atomic: bool) -> hipError_t {
    let d = tri!(ctx::bind());
    let p = tri!(address(d, ptr, wide));
    let f = tri!(all_kernels(d));
    let (op, v32) = (u32::from(atomic), value as u32);
    let mut params: [*mut c_void; 3] = [
        (&raw const p).cast_mut().cast(),
        if wide { (&raw const value).cast_mut().cast() } else { (&raw const v32).cast_mut().cast() },
        (&raw const op).cast_mut().cast(),
    ];
    let k = if wide { f[3] } else { f[2] };
    // SAFETY: the kernel's parameters, read at the launch; one thread on the caller's stream.
    cu!((d.cuLaunchKernel)(k, 1, 1, 1, 1, 1, 1, 0, stream.cast(), params.as_mut_ptr(), std::ptr::null_mut()));
    hipSuccess
}

/// The polling kernels in the current device's context.
fn kernels(d: &Driver) -> Result<(CUfunction, CUfunction), hipError_t> {
    all_kernels(d).map(|f| (f[0], f[1]))
}

/// Loads the kernels for the current device before any wait is enqueued: loading a module waits for the device's
/// work, which a wait may hold back.
pub fn ready() -> Result<(), hipError_t> {
    kernels(ctx::bind()?).map(drop)
}

/// Whether CUDA's own wait gives HIP's condition `flags` on `mask` (of `full` bits): equality and nor without a
/// mask, and-conditions always (the mask folds into the value).
pub fn native(flags: c_uint, mask: u64, full: u64) -> bool {
    match flags {
        hipStreamWaitValueEq | hipStreamWaitValueNor => mask == full,
        hipStreamWaitValueAnd => true,
        _ => false,
    }
}

/// Enqueues the polling kernel on `stream` for a 32-bit (`wide` false) or 64-bit value.
///
/// # Safety
/// `ptr` is device-accessible memory holding the value for as long as the wait is enqueued.
pub unsafe fn poll(
    stream: hipStream_t,
    ptr: *mut c_void,
    value: u64,
    mask: u64,
    flags: c_uint,
    wide: bool,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let (k32, k64) = tri!(kernels(d));
    let (p, op) = (tri!(address(d, ptr, wide)), flags);
    let (v32, m32) = (value as u32, mask as u32);
    let mut params: [*mut c_void; 4] = if wide {
        [
            (&raw const p).cast_mut().cast(),
            (&raw const value).cast_mut().cast(),
            (&raw const mask).cast_mut().cast(),
            (&raw const op).cast_mut().cast(),
        ]
    } else {
        [
            (&raw const p).cast_mut().cast(),
            (&raw const v32).cast_mut().cast(),
            (&raw const m32).cast_mut().cast(),
            (&raw const op).cast_mut().cast(),
        ]
    };
    let f = if wide { k64 } else { k32 };
    // SAFETY: the kernel's parameters, read at the launch; one thread on the caller's stream.
    cu!((d.cuLaunchKernel)(f, 1, 1, 1, 1, 1, 1, 0, stream.cast(), params.as_mut_ptr(), std::ptr::null_mut()));
    hipSuccess
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-hip/imp/wait.rs"]
mod tests;
