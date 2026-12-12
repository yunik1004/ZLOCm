//! `__managed__` variables of hipcc-compiled binaries (`__hipRegisterManagedVar`). Clang makes each a pointer
//! variable in device code, named as the variable, and a host pointer the program reads it through; the runtime
//! points both at managed memory holding the initial value. As AMD's runtime with deferred loading (its default),
//! the host pointer first points at a host copy, and the managed memory is made when the binary's code object is
//! first put on a device, from that copy (so host writes before then are kept).

use std::ffi::c_void;
use std::sync::Mutex;
use zlocm_cuda::Driver;
use zlocm_cuda::attr::CONCURRENT_MANAGED_ACCESS;
use zlocm_hip_sys::hipError_t;

/// A registered variable.
struct Var {
    /// The modules handle of its binary.
    modules: usize,
    /// The program's pointer to the variable (`void**`).
    pointer: usize,
    name: String,
    /// The host copy the pointer holds until the managed memory is made; then that memory.
    host: Vec<u8>,
    managed: Option<u64>,
}

static VARS: Mutex<Vec<Var>> = Mutex::new(Vec::new());

/// Registers a variable of `size` bytes: `*pointer` is set to a host copy of `init`.
///
/// # Safety
/// `pointer` is valid for a write, and `init` for `size` bytes of reads, for as long as the binary is registered.
pub unsafe fn register(modules: usize, pointer: *mut *mut c_void, init: *const c_void, name: String, size: usize) {
    let mut host = vec![0u8; size.max(1)];
    if !init.is_null() {
        // SAFETY: `size` readable bytes, as the caller promises.
        host[..size].copy_from_slice(unsafe { std::slice::from_raw_parts(init.cast::<u8>(), size) });
    }
    // SAFETY: as the caller promises; the copy is on the heap, where it stays while the variable is registered.
    unsafe { pointer.write(host.as_mut_ptr().cast()) };
    VARS.lock().unwrap().push(Var { modules, pointer: pointer as usize, name, host, managed: None });
}

/// Forgets the variables of an unregistered binary. Their memory, host copy or managed, is kept: the program's
/// pointer may still point at it at exit, when binaries are unregistered.
pub fn unregister(modules: usize) {
    let mut vars = VARS.lock().unwrap();
    let (gone, kept) = std::mem::take(&mut *vars).into_iter().partition(|v| v.modules == modules);
    *vars = kept;
    gone.into_iter().for_each(|v: Var| std::mem::forget(v.host));
}

/// The variables of binary `modules` with the address of their managed memory, made (from the host copy, the
/// program's pointer then moved to it) for those that have none yet. The current context is the device's.
pub fn bind(d: &Driver, modules: usize) -> Result<Vec<(String, u64)>, hipError_t> {
    let mut vars = VARS.lock().unwrap();
    let mut bound = Vec::new();
    for v in vars.iter_mut().filter(|v| v.modules == modules) {
        let at = match v.managed {
            Some(at) => at,
            None => {
                let mut at = 0;
                // SAFETY: managed memory attached globally (1), of the variable's size.
                crate::imp::ctx::check(unsafe { (d.cuMemAllocManaged)(&mut at, v.host.len(), 1) })?;
                // Written from the host where the device lets the host touch managed memory while kernels run,
                // else copied on a stream of its own: neither breaks a capture in progress on a blocking stream.
                let concurrent = crate::imp::ctx::attribute(crate::imp::ctx::current(), CONCURRENT_MANAGED_ACCESS);
                if concurrent == Ok(1) {
                    // SAFETY: the new memory, which no kernel uses yet, of the copy's size.
                    unsafe { std::ptr::copy_nonoverlapping(v.host.as_ptr(), at as usize as *mut u8, v.host.len()) };
                } else {
                    crate::kernel::copy_apart(d, at, &v.host)?;
                }
                // SAFETY: the program's pointer, valid while it is registered.
                unsafe { (v.pointer as *mut *mut c_void).write(at as usize as *mut c_void) };
                v.managed = Some(at);
                at
            }
        };
        bound.push((v.name.clone(), at));
    }
    Ok(bound)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/managed.rs"]
mod tests;
