//! Helpers of the MIOpen tests (`dnn_*.rs`): a handle on device 0 when there is a GPU and cuDNN, tensor descriptors,
//! device buffers, and CPU references shared by several tests. Included with `#[path = "common/dnn.rs"]` beside
//! `cuda.rs` and `num.rs`.
#![allow(dead_code)]

/// The shared `missing` (common/require.rs), textually: a test may also load the file as its own module.
mod require {
    include!("require.rs");
}

/// zlocm's rocBLAS in the process, which the GEMMs run on.
mod rocblas_links {
    include!("rocblas_links.rs");
}
/// zlocm's HIP runtime in the process, which MIOpen's assembly kernels run on.
mod hip_links {
    include!("hip_links.rs");
}
/// zlocm's hipBLASLt in the process, which `MIOPEN_GEMM_ENFORCE_BACKEND=5` and hipBLASLt-backend GEMMs run on.
mod hipblaslt_links {
    include!("hipblaslt_links.rs");
}
use std::ffi::c_void;
use zlocm_dnn::*;

use super::cuda;

/// `miopenStatusSuccess`, asserted.
#[track_caller]
pub fn ok(s: u32) {
    assert_eq!(s, 0, "MIOpen status {s}");
}

/// Serializes the tests of a binary that use the GPU: cuDNN captures some of its work into CUDA graphs in global
/// capture mode, during which another thread's synchronizing calls fail (`CUDA_ERROR_STREAM_CAPTURE_UNSUPPORTED`).
static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    /// The test thread's hold on `GPU`, released when the test's thread ends.
    static HOLD: std::cell::RefCell<Option<std::sync::MutexGuard<'static, ()>>> = const { std::cell::RefCell::new(None) };
}

/// A MIOpen handle on device 0 (the null stream), or `None` (the reason printed) without a GPU or cuDNN. The calling
/// test holds the GPU until its thread ends. Unless the environment names one, the user databases are new for the
/// process, under the build's temporary directory (`MIOPEN_USER_DB_PATH`): Find starts from no records, and the
/// user's are left alone.
pub fn handle() -> Option<miopenHandle_t> {
    HOLD.with(|h| {
        if h.borrow().is_none() {
            *h.borrow_mut() = Some(GPU.lock().unwrap_or_else(|e| e.into_inner()));
        }
    });
    static USER_DB: std::sync::Once = std::sync::Once::new();
    USER_DB.call_once(|| {
        if std::env::var_os("MIOPEN_USER_DB_PATH").is_none() {
            let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join("miopen-user-db")
                .join(std::process::id().to_string());
            // SAFETY: set under the GPU lock before the binary's first MIOpen call, which reads it.
            unsafe { std::env::set_var("MIOPEN_USER_DB_PATH", dir) };
        }
    });
    handle_on_device()
}

/// Creates a handle on this thread when the calling test already holds the GPU guard.
pub fn handle_on_device() -> Option<miopenHandle_t> {
    if !cuda::context() {
        return None;
    }
    if zlocm_entry::open_nvidia("libcudnn.so.9").is_err() {
        require::missing("cuDNN", require::NVIDIA_LIBS);
    }
    let mut h = std::ptr::null_mut();
    ok(unsafe { miopenCreate(&mut h) });
    Some(h)
}

/// A tensor descriptor of `lens`, packed, of the data type `t`.
pub fn tensor(t: miopenDataType_t::Type, lens: &[usize]) -> miopenTensorDescriptor_t {
    let mut d = std::ptr::null_mut();
    ok(unsafe { miopenCreateTensorDescriptor(&mut d) });
    let dims: Vec<i32> = lens.iter().map(|&l| l as i32).collect();
    ok(unsafe { miopenSetTensorDescriptor(d, t, dims.len() as i32, dims.as_ptr(), std::ptr::null()) });
    d
}

/// A tensor descriptor of `lens` and `strides`, of the data type `t`.
pub fn strided(t: miopenDataType_t::Type, lens: &[usize], strides: &[usize]) -> miopenTensorDescriptor_t {
    let mut d = std::ptr::null_mut();
    ok(unsafe { miopenCreateTensorDescriptor(&mut d) });
    let dims: Vec<i32> = lens.iter().map(|&l| l as i32).collect();
    let st: Vec<i32> = strides.iter().map(|&l| l as i32).collect();
    ok(unsafe { miopenSetTensorDescriptor(d, t, dims.len() as i32, dims.as_ptr(), st.as_ptr()) });
    d
}

pub fn f32_tensor(lens: &[usize]) -> miopenTensorDescriptor_t {
    tensor(miopenDataType_t::miopenFloat, lens)
}

/// Device memory holding `data`, as a pointer.
pub fn dev<T: Copy>(data: &[T]) -> *mut c_void {
    cuda::upload(data) as *mut c_void
}

/// Device memory of `n` zeroed values of `T`.
pub fn zeros<T: Copy + Default>(n: usize) -> *mut c_void {
    dev(&vec![T::default(); n.max(1)])
}

/// `n` values of `p` once the device is done; `p` is freed.
pub fn host<T: Copy + Default>(p: *mut c_void, n: usize) -> Vec<T> {
    cuda::download(p as u64, n)
}

/// `n` values of `p` once the device is done; `p` stays.
pub fn peek<T: Copy + Default>(p: *mut c_void, n: usize) -> Vec<T> {
    let d = zlocm_cuda::driver().unwrap();
    let mut out = vec![T::default(); n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), 0);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p as u64, size_of_val(out.as_slice())), 0);
    }
    out
}

pub fn free(p: *mut c_void) {
    cuda::free(p as u64);
}

/// Asserts `got` is within `tol` of `want`, relative to the larger of 1 and `want`'s magnitude, element by element.
#[track_caller]
pub fn close(got: &[f32], want: &[f32], tol: f32) {
    assert_eq!(got.len(), want.len(), "lengths");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let scale = w.abs().max(1.0);
        assert!((g - w).abs() <= tol * scale, "element {i}: got {g}, want {w} (tol {tol})");
    }
}

/// `n` deterministic values in [-1, 1).
pub fn data(n: usize, seed: u32) -> Vec<f32> {
    super::num::values_f32(n, seed)
}

/// The scaling factors MIOpen reads: `alpha` and `beta` as floats.
pub fn ab(alpha: &f32, beta: &f32) -> (*const c_void, *const c_void) {
    ((alpha as *const f32).cast(), (beta as *const f32).cast())
}

/// The algorithm `miopenFindConvolutionForwardAlgorithm` puts first for `y = conv(x, w)` (which registers it for
/// `miopenConvolutionForward`, as MIOpen's Find does).
#[allow(clippy::too_many_arguments)]
pub fn find_fwd(
    h: miopenHandle_t,
    xd: miopenTensorDescriptor_t,
    xp: *mut c_void,
    wd: miopenTensorDescriptor_t,
    wp: *mut c_void,
    c: miopenConvolutionDescriptor_t,
    yd: miopenTensorDescriptor_t,
    yp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> miopenConvFwdAlgorithm_t::Type {
    let mut perf = [miopenConvAlgoPerf_t::default(); 1];
    let mut got = 0;
    ok(unsafe {
        miopenFindConvolutionForwardAlgorithm(
            h,
            xd,
            xp,
            wd,
            wp,
            c,
            yd,
            yp,
            1,
            &mut got,
            perf.as_mut_ptr(),
            ws,
            ws_size,
            false,
        )
    });
    unsafe { perf[0].__bindgen_anon_1.fwd_algo }
}

/// `find_fwd` of backward data: `dx` from `dy` and `w`.
#[allow(clippy::too_many_arguments)]
pub fn find_bwd_data(
    h: miopenHandle_t,
    yd: miopenTensorDescriptor_t,
    yp: *mut c_void,
    wd: miopenTensorDescriptor_t,
    wp: *mut c_void,
    c: miopenConvolutionDescriptor_t,
    xd: miopenTensorDescriptor_t,
    xp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> miopenConvBwdDataAlgorithm_t::Type {
    let mut perf = [miopenConvAlgoPerf_t::default(); 1];
    let mut got = 0;
    ok(unsafe {
        miopenFindConvolutionBackwardDataAlgorithm(
            h,
            yd,
            yp,
            wd,
            wp,
            c,
            xd,
            xp,
            1,
            &mut got,
            perf.as_mut_ptr(),
            ws,
            ws_size,
            false,
        )
    });
    unsafe { perf[0].__bindgen_anon_1.bwd_data_algo }
}

/// `find_fwd` of backward weights: `dw` from `dy` and `x`.
#[allow(clippy::too_many_arguments)]
pub fn find_bwd_weights(
    h: miopenHandle_t,
    yd: miopenTensorDescriptor_t,
    yp: *mut c_void,
    xd: miopenTensorDescriptor_t,
    xp: *mut c_void,
    c: miopenConvolutionDescriptor_t,
    wd: miopenTensorDescriptor_t,
    wp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> miopenConvBwdWeightsAlgorithm_t::Type {
    let mut perf = [miopenConvAlgoPerf_t::default(); 1];
    let mut got = 0;
    ok(unsafe {
        miopenFindConvolutionBackwardWeightsAlgorithm(
            h,
            yd,
            yp,
            xd,
            xp,
            c,
            wd,
            wp,
            1,
            &mut got,
            perf.as_mut_ptr(),
            ws,
            ws_size,
            false,
        )
    });
    unsafe { perf[0].__bindgen_anon_1.bwd_weights_algo }
}
