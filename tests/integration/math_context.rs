//! The context zlocm's math libraries work in (`zlocm_kernels::device`), through their C functions: each library's
//! handle made, one operation on it checked, and the handle destroyed, on a thread that (a) has no current CUDA
//! context and only `hipSetDevice(0)` (zlocm's HIP, linked in, binds lazily: no context is current after it), and (b)
//! has a second context of device 0 current (`cuCtxCreate`). Each library works in device 0's primary context and
//! leaves the thread's context as it was: none in (a), the second context in (b). In (b) the work goes to a stream of
//! the primary context, which a launch in another context would fail on. Fails without a CUDA device or an NVIDIA
//! library a math library loads (cuDNN and cuSPARSELt from `ZLOCM_NVIDIA_LIBS`).
#![allow(non_snake_case)]

#[path = "common/require.rs"]
mod require;
#[path = "common/rocm.rs"]
mod rocm;

use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, CUcontext, CUstream, driver};

// The libraries, linked in for their C functions; rocSOLVER finds rocBLAS's among the process's symbols (kept by
// `rocblas`, exported by build.rs).
#[path = "common/rocblas_zlocm.rs"]
mod rocblas;

use amdhip64 as _;
use zlocm_dnn as _;
use zlocm_fft as _;
use zlocm_rand as _;
use zlocm_rocblas as _;
use zlocm_rocsolver as _;
use zlocm_rocsparse as _;
use zlocm_solver as _;
use zlocm_sparse as _;
use zlocm_sparselt as _;

type H = *mut c_void;

unsafe extern "C" {
    fn hipSetDevice(device: c_int) -> c_int;

    fn miopenCreateWithStream(handle: *mut H, stream: CUstream) -> u32;
    fn miopenDestroy(handle: H) -> u32;
    fn miopenCreateTensorDescriptor(desc: *mut H) -> u32;
    fn miopenSet4dTensorDescriptor(desc: H, dtype: u32, n: c_int, c: c_int, h: c_int, w: c_int) -> u32;
    fn miopenDestroyTensorDescriptor(desc: H) -> u32;
    fn miopenScaleTensor(handle: H, desc: H, y: u64, alpha: *const f32) -> u32;

    fn hipsparseCreate(handle: *mut H) -> u32;
    fn hipsparseDestroy(handle: H) -> u32;
    fn hipsparseSetStream(handle: H, stream: CUstream) -> u32;
    fn hipsparseXcoo2csr(handle: H, coo: u64, nnz: c_int, m: c_int, csr: u64, base: u32) -> u32;

    fn hipsparseLtInit(handle: *mut c_void) -> u32;
    fn hipsparseLtDestroy(handle: *const c_void) -> u32;
    fn hipsparseLtStructuredDescriptorInit(
        handle: *const c_void,
        mat: *mut c_void,
        rows: i64,
        cols: i64,
        ld: i64,
        alignment: u32,
        dtype: u32,
        order: u32,
        sparsity: u32,
    ) -> u32;
    fn hipsparseLtMatDescriptorDestroy(mat: *const c_void) -> u32;
    fn hipsparseLtSpMMAPrune2(
        handle: *const c_void,
        mat: *const c_void,
        sparse_a: c_int,
        op: u32,
        input: u64,
        output: u64,
        alg: u32,
        stream: CUstream,
    ) -> u32;
    fn hipsparseLtSpMMAPruneCheck2(
        handle: *const c_void,
        mat: *const c_void,
        sparse_a: c_int,
        op: u32,
        input: u64,
        valid: u64,
        stream: CUstream,
    ) -> u32;

    fn rocsparse_create_handle(handle: *mut H) -> u32;
    fn rocsparse_destroy_handle(handle: H) -> u32;
    fn rocsparse_set_stream(handle: H, stream: CUstream) -> u32;
    fn rocsparse_coo2csr(handle: H, coo: u64, nnz: c_int, m: c_int, csr: u64, base: u32) -> u32;

    fn hipsolverCreate(handle: *mut H) -> u32;
    fn hipsolverDestroy(handle: H) -> u32;
    fn hipsolverSetStream(handle: H, stream: CUstream) -> u32;
    fn hipsolverSpotrf_bufferSize(handle: H, uplo: u32, n: c_int, a: u64, lda: c_int, lwork: *mut c_int) -> u32;
    fn hipsolverSpotrf(handle: H, uplo: u32, n: c_int, a: u64, lda: c_int, w: u64, lwork: c_int, info: u64) -> u32;

    fn rocblas_create_handle(handle: *mut H) -> u32;
    fn rocblas_destroy_handle(handle: H) -> u32;
    fn rocblas_set_stream(handle: H, stream: CUstream) -> u32;
    fn rocblas_sscal(handle: H, n: c_int, alpha: *const f32, x: u64, incx: c_int) -> u32;
    fn rocsolver_spotrf(handle: H, uplo: u32, n: c_int, a: u64, lda: c_int, info: u64) -> u32;

    fn rocrand_create_generator(generator: *mut H, rng: u32) -> u32;
    fn rocrand_destroy_generator(generator: H) -> u32;
    fn rocrand_set_stream(generator: H, stream: CUstream) -> u32;
    fn rocrand_generate(generator: H, out: u64, n: usize) -> u32;

    fn hipfftPlan1d(plan: *mut H, n: c_int, kind: u32, batch: c_int) -> u32;
    fn hipfftSetStream(plan: H, stream: CUstream) -> u32;
    fn hipfftExecC2C(plan: H, input: u64, output: u64, direction: c_int) -> u32;
    fn hipfftDestroy(plan: H) -> u32;
}

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, 0, "{}", stringify!($e))
    };
}

fn cu(r: zlocm_cuda::CUresult) {
    assert_eq!(r, CUDA_SUCCESS);
}

/// The thread's current context (null for none).
fn current() -> CUcontext {
    let mut ctx = null_mut();
    cu(unsafe { (driver().unwrap().cuCtxGetCurrent)(&mut ctx) });
    ctx
}

/// Whether there is a CUDA device (else the reason is printed).
fn device() -> bool {
    let Ok(d) = driver() else {
        require::missing("CUDA driver", require::GPU);
    };
    let mut n = 0;
    if unsafe { (d.cuInit)(0) } != CUDA_SUCCESS || unsafe { (d.cuDeviceGetCount)(&mut n) } != CUDA_SUCCESS || n == 0 {
        require::missing("CUDA device", require::GPU);
    }
    true
}

/// Device 0's primary context.
fn primary() -> CUcontext {
    let mut ctx = null_mut();
    cu(unsafe { (driver().unwrap().cuDevicePrimaryCtxRetain)(&mut ctx, 0) });
    ctx
}

/// `f` with device 0's primary context pushed, popped after: the test's own work there.
fn in_primary<T>(f: impl FnOnce() -> T) -> T {
    let d = driver().unwrap();
    cu(unsafe { (d.cuCtxPushCurrent_v2)(primary()) });
    let r = f();
    let mut popped = null_mut();
    cu(unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) });
    assert_eq!(popped, primary());
    r
}

/// Device memory of the primary context holding `data`.
fn upload<T: Copy>(data: &[T]) -> u64 {
    in_primary(|| {
        let d = driver().unwrap();
        let mut p = 0;
        cu(unsafe { (d.cuMemAlloc_v2)(&mut p, size_of_val(data).max(1)) });
        cu(unsafe { (d.cuMemcpy)(p, data.as_ptr() as u64, size_of_val(data)) });
        p
    })
}

/// `n` values at `p` once the primary context's work is done; `p` is freed.
fn download<T: Copy + Default>(p: u64, n: usize) -> Vec<T> {
    in_primary(|| {
        let d = driver().unwrap();
        let mut out = vec![T::default(); n];
        cu(unsafe { (d.cuCtxSynchronize)() });
        cu(unsafe { (d.cuMemcpy)(out.as_mut_ptr() as u64, p, size_of_val(out.as_slice())) });
        cu(unsafe { (d.cuMemFree_v2)(p) });
        out
    })
}

/// Frees device memory of `upload`.
fn free(p: u64) {
    in_primary(|| cu(unsafe { (driver().unwrap().cuMemFree_v2)(p) }));
}

/// Runs `case` (a library's handle, an operation and its check, on the stream given) on a new thread, as (a) and (b)
/// of the module's description say.
fn check(case: fn(CUstream)) {
    if !device() {
        return;
    }
    std::thread::spawn(move || {
        let d = driver().unwrap();
        // (a) No context current, HIP's device set.
        assert!(current().is_null());
        assert_eq!(unsafe { hipSetDevice(0) }, 0);
        assert!(current().is_null(), "hipSetDevice binds lazily");
        case(null_mut());
        assert!(current().is_null(), "the library left a context current");

        // (b) Another context of device 0 current; the work on a stream of the primary context.
        let mut other = null_mut();
        cu(unsafe { (d.cuCtxCreate_v2)(&mut other, 0, 0) });
        assert_eq!(current(), other);
        let stream = in_primary(|| {
            let mut s = null_mut();
            cu(unsafe { (d.cuStreamCreate)(&mut s, 1) }); // CU_STREAM_NON_BLOCKING
            s
        });
        case(stream);
        assert_eq!(current(), other, "the library changed the thread's context");
        cu(unsafe { (d.cuCtxSynchronize)() });
        in_primary(|| cu(unsafe { (d.cuStreamDestroy_v2)(stream) }));
        cu(unsafe { (d.cuCtxDestroy_v2)(other) });
        assert!(current().is_null());
    })
    .join()
    .unwrap();
}

#[test]
fn miopen() {
    if zlocm_entry::open_nvidia("libcudnn.so.9").is_err() {
        require::missing("cuDNN", require::NVIDIA_LIBS);
    }
    check(|stream| {
        let y = upload(&[1f32, 2., 3., 4.]);
        let (mut h, mut desc) = (null_mut(), null_mut());
        ok!(miopenCreateWithStream(&mut h, stream));
        ok!(miopenCreateTensorDescriptor(&mut desc));
        ok!(miopenSet4dTensorDescriptor(desc, 1, 1, 1, 1, 4)); // miopenFloat
        ok!(miopenScaleTensor(h, desc, y, &3f32));
        ok!(miopenDestroyTensorDescriptor(desc));
        ok!(miopenDestroy(h));
        assert_eq!(download::<f32>(y, 4), [3., 6., 9., 12.]);
    });
}

/// Rows of a 3-row COO matrix with 4 entries, and its CSR row pointers.
const COO: [i32; 4] = [0, 0, 1, 2];
const CSR: [i32; 4] = [0, 2, 3, 4];

#[test]
fn hipsparse() {
    check(|stream| {
        let (coo, csr) = (upload(&COO), upload(&[0i32; 4]));
        let mut h = null_mut();
        ok!(hipsparseCreate(&mut h));
        ok!(hipsparseSetStream(h, stream));
        ok!(hipsparseXcoo2csr(h, coo, 4, 3, csr, 0));
        ok!(hipsparseDestroy(h));
        assert_eq!(download::<i32>(csr, 4), CSR);
        free(coo);
    });
}

#[test]
fn rocsparse() {
    check(|stream| {
        let (coo, csr) = (upload(&COO), upload(&[0i32; 4]));
        let mut h = null_mut();
        ok!(rocsparse_create_handle(&mut h));
        ok!(rocsparse_set_stream(h, stream));
        ok!(rocsparse_coo2csr(h, coo, 4, 3, csr, 0));
        ok!(rocsparse_destroy_handle(h));
        assert_eq!(download::<i32>(csr, 4), CSR);
        free(coo);
    });
}

/// hipSPARSELt's opaque structures: 11024 bytes, aligned as cuSPARSELt's.
#[repr(C, align(16))]
struct Opaque([u8; 11024]);

#[test]
fn hipsparselt() {
    if zlocm_entry::open_nvidia("libcusparseLt.so.0").is_err() {
        require::missing("cuSPARSELt", require::NVIDIA_LIBS);
    }
    check(|stream| {
        const N: usize = 32;
        // All ones, half precision: pruning keeps 2 of each 4.
        let input = upload(&[0x3c00u16; N * N]);
        let (output, valid) = (upload(&[0u16; N * N]), upload(&[1i32]));
        let (mut h, mut mat) = (Box::new(Opaque([0; 11024])), Box::new(Opaque([0; 11024])));
        let (h, mat) = (h.0.as_mut_ptr().cast::<c_void>(), mat.0.as_mut_ptr().cast::<c_void>());
        ok!(hipsparseLtInit(h));
        // HIP_R_16F, HIPSPARSE_ORDER_COL, HIPSPARSELT_SPARSITY_50_PERCENT.
        ok!(hipsparseLtStructuredDescriptorInit(h, mat, N as i64, N as i64, N as i64, 16, 2, 1, 0));
        // HIPSPARSE_OPERATION_NON_TRANSPOSE, HIPSPARSELT_PRUNE_SPMMA_TILE.
        ok!(hipsparseLtSpMMAPrune2(h, mat, 1, 0, input, output, 0, stream));
        ok!(hipsparseLtSpMMAPruneCheck2(h, mat, 1, 0, output, valid, stream));
        ok!(hipsparseLtMatDescriptorDestroy(mat));
        ok!(hipsparseLtDestroy(h));
        assert_eq!(download::<i32>(valid, 1), [0], "the pruned matrix is 2:4 sparse");
        let kept = download::<u16>(output, N * N).iter().filter(|&&v| v != 0).count();
        assert_eq!(kept, N * N / 2);
        free(input);
    });
}

/// A 2x2 symmetric positive definite matrix (column major) and the lower triangle of its Cholesky factor.
const SPD: [f32; 4] = [4., 2., 2., 3.];

fn cholesky_checked(a: u64, info: u64) {
    let (l, info) = (download::<f32>(a, 4), download::<i32>(info, 1));
    assert_eq!(info, [0]);
    assert_eq!([l[0], l[1]], [2., 1.]);
    assert!((l[3] - 2f32.sqrt()).abs() < 1e-6);
}

#[test]
fn hipsolver() {
    check(|stream| {
        let (a, info) = (upload(&SPD), upload(&[-1i32]));
        let mut h = null_mut();
        ok!(hipsolverCreate(&mut h));
        ok!(hipsolverSetStream(h, stream));
        let mut lwork = 0;
        ok!(hipsolverSpotrf_bufferSize(h, 122, 2, a, 2, &mut lwork)); // HIPBLAS_FILL_MODE_LOWER
        let work = upload(&vec![0f32; lwork.max(1) as usize]);
        ok!(hipsolverSpotrf(h, 122, 2, a, 2, work, lwork, info));
        ok!(hipsolverDestroy(h));
        cholesky_checked(a, info);
        free(work);
    });
}

#[test]
fn rocblas_and_rocsolver() {
    check(|stream| {
        let x = upload(&[1f32, 2., 3.]);
        let (a, info) = (upload(&SPD), upload(&[-1i32]));
        let mut h = null_mut();
        ok!(rocblas_create_handle(&mut h));
        ok!(rocblas_set_stream(h, stream));
        ok!(rocblas_sscal(h, 3, &2f32, x, 1));
        ok!(rocsolver_spotrf(h, 122, 2, a, 2, info)); // rocblas_fill_lower
        ok!(rocblas_destroy_handle(h));
        assert_eq!(download::<f32>(x, 3), [2., 4., 6.]);
        cholesky_checked(a, info);
    });
}

#[test]
fn rocrand() {
    check(|stream| {
        let out = upload(&[0u32; 256]);
        let mut g = null_mut();
        ok!(rocrand_create_generator(&mut g, 404)); // ROCRAND_RNG_PSEUDO_PHILOX4_32_10
        ok!(rocrand_set_stream(g, stream));
        ok!(rocrand_generate(g, out, 256));
        ok!(rocrand_destroy_generator(g));
        let v = download::<u32>(out, 256);
        assert!(v.iter().filter(|&&x| x != 0).count() > 250, "random values were written");
    });
}

#[test]
fn hipfft() {
    // Set up the rocFFT loader environment in a process that runs only this test.
    const FFT_CHILD: &str = "ZLOCM_MATH_CONTEXT_FFT_CHILD";
    if std::env::var_os(FFT_CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["hipfft", "--exact"])
            .env(FFT_CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "hipFFT context check failed: {status}");
        return;
    }
    rocm::rocfft();
    check(|stream| {
        // A unit impulse: its transform is all ones.
        let mut x = [0f32; 16];
        x[0] = 1.;
        let data = upload(&x);
        let context = current();
        let mut plan = null_mut();
        ok!(hipfftPlan1d(&mut plan, 8, 41, 1)); // HIPFFT_C2C
        assert_eq!(current(), context);
        ok!(hipfftSetStream(plan, stream));
        assert_eq!(current(), context);
        ok!(hipfftExecC2C(plan, data, data, -1)); // HIPFFT_FORWARD
        assert_eq!(current(), context);
        ok!(hipfftDestroy(plan));
        assert_eq!(current(), context);
        let y = download::<f32>(data, 16);
        assert!(y.chunks(2).all(|c| (c[0] - 1.).abs() < 1e-6 && c[1].abs() < 1e-6), "{y:?}");
    });
}
