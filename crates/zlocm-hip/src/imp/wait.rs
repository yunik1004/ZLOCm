//! Stream waits on a value that CUDA's `cuStreamWaitValue` cannot express: a mask on an equality or a nor, and any
//! greater-or-equal, which CUDA compares cyclically (`(int32_t)(*addr - value) >= 0`) where AMD's runtime compares
//! unsigned. As AMD's runtime does by default (`__amd_streamOpsWait`, a one-work-item blit kernel), a kernel of one
//! thread polls the value until the condition holds: `x = *ptr & mask`, then Gte `x >= value`, Eq `x == value`,
//! And `(x & value) != 0`, Nor `((x | value) & mask) != mask`.

use super::ctx::{self, cu, tri};
use std::collections::HashMap;
use std::ffi::{CString, c_int, c_uint, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUfunction, Driver};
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
    s
}

/// The kernels in the current device's context.
fn kernels(d: &Driver) -> Result<(CUfunction, CUfunction), hipError_t> {
    static LOADED: Mutex<Option<HashMap<c_int, (usize, usize)>>> = Mutex::new(None);
    let mut loaded = LOADED.lock().unwrap();
    let loaded = loaded.get_or_insert_with(HashMap::new);
    let device = ctx::current();
    if let Some(&(a, b)) = loaded.get(&device) {
        return Ok((a as CUfunction, b as CUfunction));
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
    let (a, b) = (function(c"wait32")?, function(c"wait64")?);
    loaded.insert(device, (a as usize, b as usize));
    Ok((a, b))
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
    let (p, op) = (ptr as u64, flags);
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
