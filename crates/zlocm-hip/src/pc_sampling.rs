//! Launch-local PC sampling state shared by HSA dispatch and translated kernels.

use std::cell::Cell;
use zlocm_hip_sys::{hipError_t, hipErrorInvalidValue};

thread_local! {
    static DISPATCH: Cell<(u64, bool)> = const { Cell::new((0, false)) };
}

pub(super) fn buffer() -> u64 {
    DISPATCH.get().0
}

pub(super) fn mark_attached() {
    DISPATCH.set((buffer(), true));
}

struct Scope((u64, bool));

impl Drop for Scope {
    fn drop(&mut self) {
        DISPATCH.set(self.0);
    }
}

/// Records whether this launch used the instrumented kernel entry.
pub(crate) unsafe fn dispatch(samples: u64, attached: *mut u8, launch: impl FnOnce() -> hipError_t) -> hipError_t {
    if attached.is_null() {
        return hipErrorInvalidValue;
    }
    let _scope = Scope(DISPATCH.replace((samples, false)));
    let status = launch();
    // SAFETY: the caller provides one writable byte.
    unsafe { attached.write(DISPATCH.get().1.into()) };
    status
}
