//! A kernel that executes `s_trap` aborts: the launch's error shows up at the next synchronization. A trap
//! leaves the CUDA context unusable, so this test has a process of its own. It runs only with ZLOCM_FAULT_TESTS=1:
//! the fault (Xid 43) can take down other work on the same GPU (Xid 109), so run it on a GPU nothing else uses.

use amdhip64::*;
use std::ffi::{CString, c_void};
use std::ptr::null_mut;
use zlocm_hip_sys::{hipFunction_t, hipMemcpyDefault, hipModule_t, hipSuccess};

/// tests/data/kernels/basic.hip for the architecture the test runs as (ZLOCM_ARCH, as zlocm reads it).
fn basic() -> &'static [u8] {
    if std::env::var("ZLOCM_ARCH").is_ok_and(|a| a == "gfx1250") {
        include_bytes!("../data/gfx1250/basic.co")
    } else {
        include_bytes!("../data/gfx950/basic.co")
    }
}

#[test]
fn trap_aborts_the_kernel() {
    if std::env::var("ZLOCM_FAULT_TESTS").as_deref() != Ok("1") {
        eprintln!("faults the GPU: skipped without ZLOCM_FAULT_TESTS=1");
        return;
    }
    let mut n = 0;
    if unsafe { hipGetDeviceCount(&mut n) } != hipSuccess || n == 0 {
        eprintln!("no CUDA device: skipped");
        return;
    }
    let image: &'static [u8] = Box::leak(basic().to_vec().into_boxed_slice());
    let (mut m, mut f): (hipModule_t, hipFunction_t) = (null_mut(), null_mut());
    let name = CString::new("trap_when").unwrap();
    unsafe {
        assert_eq!(hipModuleLoadData(&mut m, image.as_ptr() as *const c_void), hipSuccess);
        assert_eq!(hipModuleGetFunction(&mut f, m, name.as_ptr()), hipSuccess);
        let mut flag = null_mut();
        assert_eq!(hipMalloc(&mut flag, 4), hipSuccess);
        assert_eq!(hipMemcpy(flag, [7i32].as_ptr() as *const c_void, 4, hipMemcpyDefault), hipSuccess);
        let mut args = [&mut flag as *mut *mut c_void as *mut c_void];
        assert_eq!(
            hipModuleLaunchKernel(f, 1, 1, 1, 64, 1, 1, 0, null_mut(), args.as_mut_ptr(), null_mut()),
            hipSuccess
        );
        assert_ne!(hipDeviceSynchronize(), hipSuccess);
    }
}
