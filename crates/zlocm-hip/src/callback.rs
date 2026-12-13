//! Module kernels that call device functions of the program's code through pointers (rocFFT's and hipFFT's load and
//! store callbacks, which ROCm's librocfft, run by zlocm's, fuses into its kernels): `zlocmCalling`, which zlocm's
//! librocfft gets from `hipGetProcAddress`, as no HIP export may be added, names the functions for the module kernels
//! the thread launches until it is called with none. Each such kernel is translated with the programs whose images on
//! the current device hold them (`Program::with_code_calling`), so its calls through their addresses go to their
//! translations, with the calling convention every call has, and it runs on the programs' memory. A function pointer
//! the thread reads from a device variable meanwhile is named too (`note_read`): rocFFT's default callback.

use crate::kernel::{self, Program};
use zlocm_hip_sys::*;

/// The name `hipGetProcAddress` gives `calling` under.
pub const CALLING: &str = "zlocmCalling";

thread_local! {
    /// The device functions the module kernels the thread launches may call (`calling`).
    static TARGETS: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Names the device functions (`count` addresses at `functions`, each in a program's image on the current device)
/// that the module kernels this thread launches call through pointers, until called with none.
///
/// # Safety
/// `functions` holds `count` addresses, or `count` is 0.
pub unsafe extern "C" fn calling(functions: *const u64, count: usize) -> hipError_t {
    // SAFETY: the caller's.
    let list = if count == 0 || functions.is_null() {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(functions, count) }
    };
    TARGETS.with(|t| *t.borrow_mut() = list.iter().copied().filter(|&f| f != 0).collect());
    hipSuccess
}

/// The functions the thread's module kernels call, when `calling` named some.
pub fn targets() -> Option<Vec<u64>> {
    TARGETS.with(|t| (!t.borrow().is_empty()).then(|| t.borrow().clone()))
}

/// Kernel `name` of the module `module`, translated with the programs holding `targets` (each a function of a
/// program's image on the current device), loaded on the current device. With functions of several programs (a
/// callback of the program's and rocFFT's default one, which it fills in for a side without), the first holding
/// one is the base, the others placed beside it wherever they lie in device memory.
pub fn module_kernel_calling(
    module: &std::sync::Arc<Program>,
    name: &str,
    targets: &[u64],
    cluster: Option<[u32; 3]>,
) -> Result<std::sync::Arc<kernel::Loaded>, hipError_t> {
    let code = module.source.get().ok_or(hipErrorInvalidDeviceFunction)?;
    let mut programs: Vec<std::sync::Arc<Program>> = Vec::new();
    for &t in targets {
        let (p, offset) = Program::containing(t).ok_or(hipErrorInvalidDeviceFunction)?;
        if !p.has_function(offset) {
            return Err(hipErrorInvalidDeviceFunction);
        }
        if !programs.iter().any(|q| std::sync::Arc::ptr_eq(q, &p)) {
            programs.push(p);
        }
    }
    let Some(program) = programs.first().cloned() else { return Err(hipErrorInvalidDeviceFunction) };
    let mut targets = targets.to_vec();
    targets.sort_unstable();
    targets.dedup();
    program.with_code_calling(code, &targets, &programs[1..])?.load_with_cluster(name, cluster)
}

/// Notes a function pointer the thread read from a device variable while it names its callbacks (`calling`): the
/// default callback rocFFT reads for a side without one (`SetDefaultCallback`, powX.cpp:441-524, of ROCm 7.2.4), which its kernel
/// then calls as it does the program's.
pub fn note_read(value: u64) {
    if TARGETS.with(|t| t.borrow().is_empty() || t.borrow().contains(&value)) {
        return;
    }
    if Program::containing(value).is_some_and(|(p, offset)| p.has_function(offset)) {
        TARGETS.with(|t| t.borrow_mut().push(value));
    }
}
