//! A kernel that executes `s_trap` aborts: the launch's error shows up at the next synchronization. A trap
//! leaves the CUDA context unusable, so this test has a process of its own. It runs only with ZLOCM_FAULT_TESTS=1:
//! the fault (Xid 43) can take down other work on the same GPU (Xid 109), so run it on a GPU nothing else uses.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::*;
use zlocm_hip_sys::hipSuccess;

#[test]
fn trap_aborts_the_kernel() {
    if std::env::var("ZLOCM_FAULT_TESTS").as_deref() != Ok("1") {
        eprintln!("faults the GPU: skipped without ZLOCM_FAULT_TESTS=1");
        return;
    }
    if !have_device() {
        return;
    }
    let f = function("trap_when");
    let mut flag = upload(&[7i32]);
    launch(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut flag)]);
    assert_ne!(unsafe { amdhip64::hipDeviceSynchronize() }, hipSuccess);
}
