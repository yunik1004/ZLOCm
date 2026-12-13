//! Backing allocations and modules follow a graph's CUDA user-object references through capture, clones and
//! executions. CUDA's destructor only queues cleanup, since unloading a module can call CUDA.

use super::ctx;
use libloading::os::unix::{Library, RTLD_LAZY};
use std::ffi::{c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};
use zlocm_cuda::{CUgraph, CUstream, CUuserObject, Driver};
use zlocm_hip_sys::{
    hipError_t, hipErrorOperatingSystem, hipGraphUserObjectMove, hipStreamCaptureStatusActive,
    hipUserObjectNoDestructorSync,
};

type Cleanup = Box<dyn FnOnce() + Send>;
static CLEANUP: OnceLock<Result<Sender<Cleanup>, hipError_t>> = OnceLock::new();

fn library_handle() -> Result<Option<Library>, hipError_t> {
    let path = zlocm_entry::own_path().ok_or(hipErrorOperatingSystem)?;
    const RTLD_NOLOAD: c_int = 4;
    // SAFETY: Only opens the already loaded image containing this code. No initializers can run.
    if let Ok(library) = unsafe { Library::open(Some(&path), RTLD_LAZY | RTLD_NOLOAD) } {
        return Ok(Some(library));
    }
    // The Rust test executables link HIP statically, so the code already has process lifetime.
    if let Ok(exe) = std::env::current_exe()
        && std::fs::canonicalize(path).is_ok_and(|path| path == exe)
    {
        return Ok(None);
    }
    Err(hipErrorOperatingSystem)
}

/// Keeps callbacks in this HIP image mapped until the process exits.
pub(crate) fn keep_library_loaded() -> Result<(), hipError_t> {
    let library = library_handle()?;
    std::mem::forget(library);
    Ok(())
}

fn cleanup_sender() -> Result<&'static Sender<Cleanup>, hipError_t> {
    CLEANUP
        .get_or_init(|| {
            let library = library_handle()?;
            let (sender, receiver) = mpsc::channel::<Cleanup>();
            std::thread::Builder::new()
                .name("zlocm-graph-cleanup".into())
                .spawn(move || {
                    for job in receiver {
                        if let Err(payload) = catch_unwind(AssertUnwindSafe(job)) {
                            // A panic payload may itself panic on drop. Keep the worker available for later jobs.
                            std::mem::forget(payload);
                        }
                    }
                })
                .map_err(|_| hipErrorOperatingSystem)?;
            // CUDA may call `release` after the caller closes its handle, and the worker stays alive for reuse.
            std::mem::forget(library);
            Ok(sender)
        })
        .as_ref()
        .map_err(|&e| e)
}

fn enqueue(sender: &Sender<Cleanup>, job: Cleanup) {
    if let Err(mpsc::SendError(job)) = sender.send(job) {
        // The CUDA callback still cannot run driver calls if the worker has stopped.
        std::mem::forget(job);
    }
}

unsafe extern "C" fn release(p: *mut c_void) {
    // SAFETY: the one payload passed to cuUserObjectCreate, reclaimed when CUDA drops the last reference.
    let (sender, job) = *unsafe { Box::from_raw(p.cast::<(&'static Sender<Cleanup>, Cleanup)>()) };
    enqueue(sender, job);
}

/// A provisional graph-owned reference. Roll it back if the operation that needed it fails.
pub(crate) struct Hold<'a> {
    driver: &'a Driver,
    graph: CUgraph,
    object: CUuserObject,
}

impl Hold<'_> {
    /// Leaves the reference owned by the graph.
    pub(crate) fn commit(mut self) {
        self.object = null_mut();
    }
}

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        if !self.object.is_null() {
            // SAFETY: this graph owns the provisional reference.
            unsafe { (self.driver.cuGraphReleaseUserObject)(self.graph, self.object, 1) };
        }
    }
}

/// Holds `resource` through all the graph's CUDA users, including work queued before execution destruction.
pub(crate) fn retain<T: Send + 'static>(d: &Driver, graph: CUgraph, resource: T) -> Result<Hold<'_>, hipError_t> {
    let sender = cleanup_sender()?;
    let job: Cleanup = Box::new(move || drop(resource));
    let payload = Box::into_raw(Box::new((sender, job)));
    let mut object = null_mut();
    // SAFETY: the payload is exclusively owned by the reference on success. No CUDA calls take place in release.
    let r =
        unsafe { (d.cuUserObjectCreate)(&mut object, payload.cast(), Some(release), 1, hipUserObjectNoDestructorSync) };
    if r != 0 {
        // SAFETY: the failed creation did not take ownership.
        drop(unsafe { Box::from_raw(payload) });
        return Err(ctx::hip(r));
    }
    // SAFETY: move the caller's initial reference into the graph.
    let r = unsafe { (d.cuGraphRetainUserObject)(graph, object, 1, hipGraphUserObjectMove) };
    if r != 0 {
        // SAFETY: the failure left the initial reference with the caller.
        unsafe { (d.cuUserObjectRelease)(object, 1) };
        return Err(ctx::hip(r));
    }
    Ok(Hold { driver: d, graph, object })
}

/// The active capture graph of `stream`, if any.
pub(crate) fn capturing(d: &Driver, stream: CUstream) -> Result<Option<CUgraph>, hipError_t> {
    let (mut status, mut graph) = (0, null_mut());
    // SAFETY: CUDA writes the status and, for an active capture, its graph.
    ctx::check(unsafe {
        (d.cuStreamGetCaptureInfo_v2)(stream, &mut status, null_mut(), &mut graph, null_mut(), null_mut())
    })?;
    Ok((status == hipStreamCaptureStatusActive).then_some(graph))
}

/// A CUDA graph clone whose CUDA resources live through a destination graph's asynchronous users.
pub(crate) struct GraphClone {
    pub(crate) device: c_int,
    pub(crate) graph: usize,
}

impl Drop for GraphClone {
    fn drop(&mut self) {
        // SAFETY: we own the clone and hold a reference to it until this point.
        ctx::on_device(self.device, |d| unsafe {
            (d.cuGraphDestroy)(self.graph as CUgraph);
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-hip/graph_resources.rs"]
mod tests;
