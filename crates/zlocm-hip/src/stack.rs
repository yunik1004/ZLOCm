//! `hipLimitStackSize`: the private segment bytes a work-item of a kernel with a dynamic stack (recursion,
//! variable-size allocas) gets at least, per device, as ROCm's runtime (CLR) keeps it: 1024 bytes until set, set
//! values rounded up to 16, and no more than its scratch can address per lane (`max`).

use crate::imp::ctx;
use std::collections::HashMap;
use std::ffi::c_int;
use std::sync::{Arc, Mutex};
use zlocm_cuda::Driver;
use zlocm_hip_sys::hipError_t;
use zlocm_isa::Family;
use zlocm_loader::kernel::Kernel;

static SIZES: Mutex<Option<HashMap<c_int, u64>>> = Mutex::new(None);

/// CLR's `kMaxStackSize9X` and `kMaxStackSize12X`: 15 or 18 bits of 256-byte scratch units over a wave of 64 or
/// 32, less 64 bytes the compiler needs.
fn max() -> u64 {
    match ctx::profile().family {
        Family::Gfx9 => ((1 << 15) - 1) * 256 / 64 - 64,
        _ => ((1 << 18) - 1) * 256 / 32 - 64,
    }
}

/// The stack size of `device`.
pub fn get(device: c_int) -> u64 {
    SIZES.lock().unwrap().as_ref().and_then(|s| s.get(&device).copied()).unwrap_or(1024)
}

/// Sets the stack size of `device`; false (and nothing set) when `bytes` is more than `max`.
pub fn set(device: c_int, bytes: u64) -> bool {
    if bytes > max() {
        return false;
    }
    SIZES.lock().unwrap().get_or_insert_with(HashMap::new).insert(device, bytes.next_multiple_of(16));
    true
}

/// `hipDeviceSetLimit(hipLimitStackSize, bytes)` on the current device: as CLR's, any size up to `max` succeeds and
/// is recorded. CUDA's own stack is left alone: `reserve` raises it for the kernels that recurse (and it is never
/// lowered below that), and CUDA sizes the fixed stacks of the others itself.
pub fn limit(bytes: u64) -> Result<(), hipError_t> {
    if set(ctx::current(), bytes) { Ok(()) } else { Err(zlocm_hip_sys::hipErrorInvalidValue) }
}

/// The current device's stack size, if `kernel` has a dynamic stack (kernel_code_properties bit 11).
pub fn of(kernel: &Kernel) -> Option<u64> {
    (kernel.descriptor.kernel_code_properties >> 11 & 1 == 1).then(|| get(ctx::current()))
}

/// `kernel` with a private segment of at least `bytes`, as CLR launches it.
pub fn sized(kernel: &Kernel, bytes: u64) -> Arc<Kernel> {
    let size = kernel.private_segment_fixed_size.max(kernel.descriptor.private_segment_fixed_size).max(bytes as u32);
    Arc::new(Kernel { private_segment_fixed_size: size, ..kernel.clone() })
}

/// Whether the PTX of `m` has a function that may call itself (through others too): a kernel recursing.
pub fn recursive(m: &zlocm_ptx::Module) -> bool {
    let name = |l: &str| {
        let at = l.find("zlocm_")?;
        let end = l[at..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(l.len(), |e| at + e);
        Some(l[at..end].to_string())
    };
    let mut calls: HashMap<String, Vec<String>> = HashMap::new();
    let mut current = String::new();
    for line in m.parts.iter().chain([&m.ptx]).flat_map(|p| p.lines()) {
        let line = line.trim_start();
        if line.starts_with(".func") || line.starts_with(".visible .entry") {
            // A function's name follows its result parameters.
            current = name(line.rsplit_once(") zlocm_").map_or(line, |(_, r)| &line[line.len() - r.len() - 6..]))
                .unwrap_or_default();
        } else if line.contains("call")
            && let Some(callee) = name(line)
        {
            calls.entry(current.clone()).or_default().push(callee);
        }
    }
    // A cycle: a function reached again while its calls are being followed.
    fn cycle(f: &str, calls: &HashMap<String, Vec<String>>, open: &mut Vec<String>, done: &mut Vec<String>) -> bool {
        if open.iter().any(|o| o == f) {
            return true;
        }
        if done.iter().any(|d| d == f) {
            return false;
        }
        open.push(f.to_string());
        let found = calls.get(f).into_iter().flatten().any(|g| cycle(g, calls, open, done));
        open.pop();
        done.push(f.to_string());
        found
    }
    let (mut open, mut done) = (Vec::new(), Vec::new());
    calls.keys().any(|f| cycle(f, &calls, &mut open, &mut done))
}

/// Raises CUDA's per-thread stack (`CU_LIMIT_STACK_SIZE`, never lowered) to 16 times `bytes` of AMD stack, for a
/// kernel that recurses: its recursion is recursion of PTX functions, whose frames carry the callee's registers (a
/// Fibonacci function's: 544 bytes for its 64-byte AMD frame). An estimate, as no frame bound is known before
/// ptxas; a limit CUDA refuses (it reserves the stack for every thread the GPU holds) is left as it is.
pub fn reserve(d: &Driver, bytes: u64) -> Result<(), hipError_t> {
    let mut have = 0usize;
    // SAFETY: writes one usize; limit 0 is CU_LIMIT_STACK_SIZE.
    ctx::check(unsafe { (d.cuCtxGetLimit)(&mut have, 0) })?;
    let want = (16 * bytes) as usize;
    if have < want {
        // SAFETY: plain value arguments.
        let _ = unsafe { (d.cuCtxSetLimit)(0, want) };
    }
    Ok(())
}
