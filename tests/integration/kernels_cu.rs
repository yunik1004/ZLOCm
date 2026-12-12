//! zlocm-kernels: a kernel nvcc compiled from tests/data/cu/test.cu, loaded and launched on device 0. Returns early,
//! passing, when there is no CUDA device.

use zlocm_kernels::{Kernels, Shape, args};

#[path = "common/cuda.rs"]
mod cuda;

use cuda::*;

static TEST: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/test.fatbin")));

#[test]
fn launches_a_kernel_by_name() {
    if !context() {
        return;
    }
    let n = 1000u64;
    let x = upload(&(0..n).map(|i| i as f32).collect::<Vec<_>>());
    let a = 2.5f32;
    unsafe { TEST.launch("add", Shape::linear(n, 256), std::ptr::null_mut(), &args![x, a, n]) }.unwrap();
    let got: Vec<f32> = download(x, n as usize);
    assert!(got.iter().enumerate().all(|(i, &v)| v == i as f32 + 2.5));
    assert_eq!(TEST.function("missing"), Err(500), "CUDA_ERROR_NOT_FOUND");
}
