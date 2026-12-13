//! Helpers of the tests on CUDA libraries (hipBLAS, hipBLASLt, RCCL), through zlocm-cuda's driver: the device's
//! primary context and device memory. Included with `#[path = "common/cuda.rs"]`.
#![allow(dead_code)]

/// The shared `missing` (common/require.rs), textually: a test may also load the file as its own module.
mod require {
    include!("require.rs");
}
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};

/// Makes device 0's primary context current; fails the test without a CUDA driver or device (always true).
pub fn context() -> bool {
    let Ok(d) = driver() else {
        require::missing("CUDA driver", require::GPU);
    };
    let (mut n, mut ctx) = (0, null_mut());
    unsafe {
        if (d.cuInit)(0) != CUDA_SUCCESS || (d.cuDeviceGetCount)(&mut n) != CUDA_SUCCESS || n == 0 {
            require::missing("CUDA device", require::GPU);
        }
        assert_eq!((d.cuDevicePrimaryCtxRetain)(&mut ctx, 0), CUDA_SUCCESS);
        assert_eq!((d.cuCtxSetCurrent)(ctx), CUDA_SUCCESS);
    }
    true
}

/// Device 0's multiprocessors.
pub fn multiprocessors() -> usize {
    let d = driver().unwrap();
    let mut n = 0;
    const MULTIPROCESSOR_COUNT: i32 = 16;
    assert_eq!(unsafe { (d.cuDeviceGetAttribute)(&mut n, MULTIPROCESSOR_COUNT, 0) }, CUDA_SUCCESS);
    n as usize
}

/// Device memory holding `data`.
pub fn upload<T: Copy>(data: &[T]) -> u64 {
    let d = driver().unwrap();
    let bytes = size_of_val(data);
    let mut p = 0;
    unsafe {
        // At least a byte allocated, so that empty data has an address too; only the data's bytes copied.
        assert_eq!((d.cuMemAlloc_v2)(&mut p, bytes.max(1)), CUDA_SUCCESS);
        if bytes > 0 {
            assert_eq!((d.cuMemcpy)(p, data.as_ptr() as u64, bytes), CUDA_SUCCESS);
        }
    }
    p
}

/// `n` values of the device memory `p`, once the context's work is done; `p` is freed.
pub fn download<T: Copy + Default>(p: u64, n: usize) -> Vec<T> {
    let d = driver().unwrap();
    let mut out = vec![T::default(); n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p, size_of_val(out.as_slice())), CUDA_SUCCESS);
    }
    free(p);
    out
}

pub fn free(p: u64) {
    assert_eq!(unsafe { (driver().unwrap().cuMemFree_v2)(p) }, CUDA_SUCCESS);
}
