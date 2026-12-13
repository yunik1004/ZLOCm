//! zlocm-kernels: a kernel nvcc compiled from tests/data/cu/test.cu, loaded and launched on device 0, also first in a
//! stream being captured. Fails when there is no CUDA device.

use zlocm_kernels::{Kernels, Shape, args};

#[path = "common/cuda.rs"]
mod cuda;

use cuda::*;

static TEST: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/test.fatbin")));

/// Held by each test: a capture in global mode forbids the other tests' allocations and copies meanwhile.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn launches_a_kernel_by_name() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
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

/// The module loads on the kernel's first launch, which is captured in a stream in global capture mode: the capture
/// stays valid, and the graph's replays run the kernel.
#[test]
fn loads_its_module_in_a_stream_capture() {
    // Its own module: loaded by no other test.
    static CAPTURED: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/test.fatbin")));
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !context() {
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    let n = 1000u64;
    let x = upload(&(0..n).map(|i| i as f32).collect::<Vec<_>>());
    let a = 1.5f32;
    let (mut stream, mut graph, mut exec) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
        // CU_STREAM_NON_BLOCKING; CU_STREAM_CAPTURE_MODE_GLOBAL.
        assert_eq!((d.cuStreamCreate)(&mut stream, 1), 0);
        assert_eq!((d.cuStreamBeginCapture_v2)(stream, 0), 0);
        let launched = CAPTURED.launch("add", Shape::linear(n, 256), stream, &args![x, a, n]);
        assert_eq!((d.cuStreamEndCapture)(stream, &mut graph), 0, "the capture is valid");
        launched.unwrap();
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut exec, graph, 0), 0);
        for _ in 0..2 {
            assert_eq!((d.cuGraphLaunch)(exec, stream), 0);
        }
        assert_eq!((d.cuStreamSynchronize)(stream), 0);
        (d.cuGraphExecDestroy)(exec);
        (d.cuGraphDestroy)(graph);
        (d.cuStreamDestroy_v2)(stream);
    }
    let got: Vec<f32> = download(x, n as usize);
    assert!(got.iter().enumerate().all(|(i, &v)| v == i as f32 + 3.0), "two replays add 1.5 twice");
}
