// The hipBLAS functions cuBLAS has no function for with the same arguments, made of cuBLAS functions; included in
// hipblas.rs. tools/gen-hipblas.py makes their batched forms (a call of these per batch).
//
// LAPACK-like functions without a batch (getrf, getrs, geqrf, gels) are cuBLAS's batched ones over one matrix,
// the arrays of one pointer in device memory; trtri solves A X = I (trsm); complex spr updates the full matrix
// unpacked from AP (tpttr, syr, trttp); the half and bfloat16 level-1 functions are the `Ex` ones of their type.

use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasMath_t::*;

/// Bytes of an element of type `t` (0 for the sub-byte types, which batched operands do not use).
pub fn elem_size(t: hipDataType::Type) -> isize {
    match t {
        HIP_R_8I | HIP_R_8U | HIP_R_8F_E4M3 | HIP_R_8F_E5M2 | HIP_R_8F_UE8M0 | HIP_R_8F_E4M3_FNUZ
        | HIP_R_8F_E5M2_FNUZ => 1,
        HIP_R_16F | HIP_R_16BF | HIP_R_16I | HIP_R_16U | HIP_C_8I | HIP_C_8U => 2,
        HIP_R_32F | HIP_R_32I | HIP_R_32U | HIP_C_16F | HIP_C_16BF | HIP_C_16I | HIP_C_16U => 4,
        HIP_R_64F | HIP_R_64I | HIP_R_64U | HIP_C_32F | HIP_C_32I | HIP_C_32U => 8,
        HIP_C_64F | HIP_C_64I | HIP_C_64U => 16,
        _ => 0,
    }
}

/// Math modes: hipBLAS's values and cuBLAS's (`cublasMath_t`).
const MATH: [(u32, u32); 6] = [
    (HIPBLAS_DEFAULT_MATH, 0),
    (HIPBLAS_TENSOR_OP_MATH, 1),
    (HIPBLAS_PEDANTIC_MATH, 2),
    (HIPBLAS_TF32_TENSOR_OP_MATH, 3),
    (HIPBLAS_XF32_XDL_MATH, 3),
    (HIPBLAS_MATH_DISALLOW_REDUCED_PRECISION_REDUCTION, 16),
];

pub unsafe fn hipblasSetMathMode(handle: hipblasHandle_t, mode: hipblasMath_t::Type) -> hipblasStatus_t::Type {
    static F: OnceLock<Option<unsafe extern "C" fn(Cu, u32) -> nv::Status>> = OnceLock::new();
    let (cu, h) = match prepare(handle) {
        Ok(p) => p,
        Err(s) => return s,
    };
    let Some(m) = MATH.iter().find(|p| p.0 == mode).map(|p| p.1) else { return HIPBLAS_STATUS_INVALID_ENUM };
    match cu.function(&F, c"cublasSetMathMode") {
        // SAFETY: the handle's cuBLAS handle.
        Some(f) => convert::status(unsafe { f(h, m) }),
        None => HIPBLAS_STATUS_NOT_SUPPORTED,
    }
}

pub unsafe fn hipblasGetMathMode(handle: hipblasHandle_t, mode: *mut hipblasMath_t::Type) -> hipblasStatus_t::Type {
    static F: OnceLock<Option<unsafe extern "C" fn(Cu, *mut u32) -> nv::Status>> = OnceLock::new();
    let (cu, h) = match prepare(handle) {
        Ok(p) => p,
        Err(s) => return s,
    };
    let Some(f) = cu.function(&F, c"cublasGetMathMode") else { return HIPBLAS_STATUS_NOT_SUPPORTED };
    let mut m = 0;
    // SAFETY: the handle's cuBLAS handle; cuBLAS writes the mode.
    let s = convert::status(unsafe { f(h, &mut m) });
    if s == HIPBLAS_STATUS_SUCCESS {
        // The reduction flag aside, the mode's first hipBLAS name.
        let base = MATH.iter().find(|p| p.1 == m & !16).map_or(HIPBLAS_DEFAULT_MATH, |p| p.0);
        // SAFETY: the caller's pointer.
        unsafe { *mode = if m == 16 { HIPBLAS_MATH_DISALLOW_REDUCED_PRECISION_REDUCTION } else { base } };
    }
    s
}

// GEMMs with flags: hipBLAS's flags (packed int8 layouts, f16 conversions) have no cuBLAS counterpart and change
// no result; they are ignored.

pub unsafe fn hipblasGemmExWithFlags(
    handle: hipblasHandle_t,
    ta: Op,
    tb: Op,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const c_void,
    a: *const c_void,
    at: Ty,
    lda: c_int,
    b: *const c_void,
    bt: Ty,
    ldb: c_int,
    beta: *const c_void,
    c: *mut c_void,
    ct: Ty,
    ldc: c_int,
    compute: hipblasComputeType_t::Type,
    algo: hipblasGemmAlgo_t::Type,
    _flags: hipblasGemmFlags_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    unsafe { hipblasGemmEx(handle, ta, tb, m, n, k, alpha, a, at, lda, b, bt, ldb, beta, c, ct, ldc, compute, algo) }
}

pub unsafe fn hipblasGemmExWithFlags_64(
    handle: hipblasHandle_t,
    ta: Op,
    tb: Op,
    m: i64,
    n: i64,
    k: i64,
    alpha: *const c_void,
    a: *const c_void,
    at: Ty,
    lda: i64,
    b: *const c_void,
    bt: Ty,
    ldb: i64,
    beta: *const c_void,
    c: *mut c_void,
    ct: Ty,
    ldc: i64,
    compute: hipblasComputeType_t::Type,
    algo: hipblasGemmAlgo_t::Type,
    _flags: hipblasGemmFlags_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    unsafe { hipblasGemmEx_64(handle, ta, tb, m, n, k, alpha, a, at, lda, b, bt, ldb, beta, c, ct, ldc, compute, algo) }
}

pub unsafe fn hipblasGemmBatchedExWithFlags(
    handle: hipblasHandle_t,
    ta: Op,
    tb: Op,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const c_void,
    a: *mut *const c_void,
    at: Ty,
    lda: c_int,
    b: *mut *const c_void,
    bt: Ty,
    ldb: c_int,
    beta: *const c_void,
    c: *mut *mut c_void,
    ct: Ty,
    ldc: c_int,
    count: c_int,
    compute: hipblasComputeType_t::Type,
    algo: hipblasGemmAlgo_t::Type,
    _flags: hipblasGemmFlags_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    unsafe {
        hipblasGemmBatchedEx(
            handle, ta, tb, m, n, k, alpha, a, at, lda, b, bt, ldb, beta, c, ct, ldc, count, compute, algo,
        )
    }
}

pub unsafe fn hipblasGemmBatchedExWithFlags_64(
    handle: hipblasHandle_t,
    ta: Op,
    tb: Op,
    m: i64,
    n: i64,
    k: i64,
    alpha: *const c_void,
    a: *mut *const c_void,
    at: Ty,
    lda: i64,
    b: *mut *const c_void,
    bt: Ty,
    ldb: i64,
    beta: *const c_void,
    c: *mut *mut c_void,
    ct: Ty,
    ldc: i64,
    count: i64,
    compute: hipblasComputeType_t::Type,
    algo: hipblasGemmAlgo_t::Type,
    _flags: hipblasGemmFlags_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    unsafe {
        hipblasGemmBatchedEx_64(
            handle, ta, tb, m, n, k, alpha, a, at, lda, b, bt, ldb, beta, c, ct, ldc, count, compute, algo,
        )
    }
}

pub unsafe fn hipblasGemmStridedBatchedExWithFlags(
    handle: hipblasHandle_t,
    ta: Op,
    tb: Op,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const c_void,
    a: *const c_void,
    at: Ty,
    lda: c_int,
    sa: hipblasStride,
    b: *const c_void,
    bt: Ty,
    ldb: c_int,
    sb: hipblasStride,
    beta: *const c_void,
    c: *mut c_void,
    ct: Ty,
    ldc: c_int,
    sc: hipblasStride,
    count: c_int,
    compute: hipblasComputeType_t::Type,
    algo: hipblasGemmAlgo_t::Type,
    _flags: hipblasGemmFlags_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    unsafe {
        hipblasGemmStridedBatchedEx(
            handle, ta, tb, m, n, k, alpha, a, at, lda, sa, b, bt, ldb, sb, beta, c, ct, ldc, sc, count, compute, algo,
        )
    }
}

pub unsafe fn hipblasGemmStridedBatchedExWithFlags_64(
    handle: hipblasHandle_t,
    ta: Op,
    tb: Op,
    m: i64,
    n: i64,
    k: i64,
    alpha: *const c_void,
    a: *const c_void,
    at: Ty,
    lda: i64,
    sa: hipblasStride,
    b: *const c_void,
    bt: Ty,
    ldb: i64,
    sb: hipblasStride,
    beta: *const c_void,
    c: *mut c_void,
    ct: Ty,
    ldc: i64,
    sc: hipblasStride,
    count: i64,
    compute: hipblasComputeType_t::Type,
    algo: hipblasGemmAlgo_t::Type,
    _flags: hipblasGemmFlags_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    unsafe {
        hipblasGemmStridedBatchedEx_64(
            handle, ta, tb, m, n, k, alpha, a, at, lda, sa, b, bt, ldb, sb, beta, c, ct, ldc, sc, count, compute, algo,
        )
    }
}

// Half and bfloat16 level-1 functions, accumulating in f32 as hipBLAS does.

/// alpha as an f32 on the host, whichever pointer mode the handle is in: cuBLAS's half axpy takes its scalar in
/// the f32 it computes in.
fn alpha_f32(cu: &Cublas, h: Cu, alpha: *const hipblasHalf) -> Result<f32, u32> {
    let mut mode = 0;
    // SAFETY: the handle's cuBLAS handle; cuBLAS writes the mode.
    let s = convert::status(unsafe { (cu.cublasGetPointerMode_v2)(h, &mut mode) });
    if s != HIPBLAS_STATUS_SUCCESS {
        return Err(s);
    }
    let bits = if mode == 0 {
        // SAFETY: the caller's host scalar.
        unsafe { alpha.read() }
    } else {
        // SAFETY: the caller's device scalar, read once the work before it is done.
        unsafe { pointers(cu, h, alpha, 1)?[0] }
    };
    Ok(half_to_f32(bits))
}

/// The value of an IEEE half.
fn half_to_f32(h: u16) -> f32 {
    let (sign, exp, man) = ((h >> 15) as u32, ((h >> 10) & 31) as i32, (h & 1023) as f32);
    let v = match exp {
        0 => man * 2f32.powi(-24),
        31 if man == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        e => (1.0 + man / 1024.0) * 2f32.powi(e - 15),
    };
    if sign == 1 { -v } else { v }
}

macro_rules! haxpy {
    ($($name:ident($int:ty) = $ex:ident;)*) => {
        $(
            pub unsafe fn $name(
                handle: hipblasHandle_t,
                n: $int,
                alpha: *const hipblasHalf,
                x: *const hipblasHalf,
                incx: $int,
                y: *mut hipblasHalf,
                incy: $int,
            ) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let a = match alpha_f32(cu, h, alpha) {
                    Ok(a) => a,
                    Err(s) => return s,
                };
                let (x, y, f, r) = (x.cast(), y.cast(), HIP_R_16F, HIP_R_32F);
                let pa = (&a as *const f32).cast();
                // SAFETY: the caller's vectors, typed; alpha on the host while the call reads it.
                host_pointers(cu, h, || unsafe { $ex(handle, n, pa, r, x, f, incx, y, f, incy, r) })
            }
        )*
    };
}

haxpy! {
    hipblasHaxpy(c_int) = hipblasAxpyEx;
    hipblasHaxpy_64(i64) = hipblasAxpyEx_64;
}

macro_rules! dots {
    ($($name:ident, $name64:ident: $t:ty = $code:ident;)*) => {
        $(
            pub unsafe fn $name(
                handle: hipblasHandle_t,
                n: c_int,
                x: *const $t,
                incx: c_int,
                y: *const $t,
                incy: c_int,
                result: *mut $t,
            ) -> hipblasStatus_t::Type {
                let (x, y, r) = (x.cast(), y.cast(), result.cast());
                // SAFETY: the caller's arguments, typed.
                unsafe { hipblasDotEx(handle, n, x, $code, incx, y, $code, incy, r, $code, HIP_R_32F) }
            }

            pub unsafe fn $name64(
                handle: hipblasHandle_t,
                n: i64,
                x: *const $t,
                incx: i64,
                y: *const $t,
                incy: i64,
                result: *mut $t,
            ) -> hipblasStatus_t::Type {
                let (x, y, r) = (x.cast(), y.cast(), result.cast());
                // SAFETY: the caller's arguments, typed.
                unsafe { hipblasDotEx_64(handle, n, x, $code, incx, y, $code, incy, r, $code, HIP_R_32F) }
            }
        )*
    };
}

dots! {
    hipblasHdot, hipblasHdot_64: hipblasHalf = HIP_R_16F;
    hipblasBfdot, hipblasBfdot_64: hipblasBfloat16 = HIP_R_16BF;
}

/// Device memory for a call's own use, freed when dropped (after the stream is waited for).
struct Scratch(u64);

impl Scratch {
    fn new(bytes: usize) -> Result<Scratch, u32> {
        let d = driver().ok_or(HIPBLAS_STATUS_NOT_INITIALIZED)?;
        let mut p = 0;
        // SAFETY: the driver writes the allocation.
        match unsafe { (d.alloc)(&mut p, bytes.max(1)) } {
            0 => Ok(Scratch(p)),
            _ => Err(HIPBLAS_STATUS_ALLOC_FAILED),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(d) = driver() {
            // SAFETY: the allocation `new` made, no longer used.
            unsafe { (d.free)(self.0) };
        }
    }
}

/// The handle's stream.
fn stream_of(cu: &Cublas, h: Cu) -> Result<*mut c_void, u32> {
    let mut s = std::ptr::null_mut();
    // SAFETY: the handle's cuBLAS handle; cuBLAS writes the stream.
    match convert::status(unsafe { (cu.cublasGetStream_v2)(h, &mut s) }) {
        HIPBLAS_STATUS_SUCCESS => Ok(s),
        e => Err(e),
    }
}

/// Runs `call` with `ptrs` copied to device memory (an array of one pointer each, in order), and waits for the
/// handle's stream before the memory goes.
fn with_arrays(cu: &Cublas, h: Cu, ptrs: &[u64], call: impl FnOnce(&[u64]) -> u32) -> u32 {
    let run = || -> Result<u32, u32> {
        let d = driver().ok_or(HIPBLAS_STATUS_NOT_INITIALIZED)?;
        let stream = stream_of(cu, h)?;
        let mem = Scratch::new(8 * ptrs.len())?;
        // SAFETY: the pointers into the new device memory, on the stream; the copy from pageable memory is done
        // with the host buffer when it returns.
        if unsafe { (d.upload)(mem.0, ptrs.as_ptr().cast(), 8 * ptrs.len(), stream) } != 0 {
            return Err(HIPBLAS_STATUS_EXECUTION_FAILED);
        }
        let arrays: Vec<u64> = (0..ptrs.len() as u64).map(|k| mem.0 + 8 * k).collect();
        let s = call(&arrays);
        // SAFETY: the stream the call queued its work on.
        unsafe { (d.sync)(stream) };
        Ok(s)
    };
    run().unwrap_or_else(|e| e)
}

macro_rules! lapack {
    ($($t:ty: $getrf:ident $getrs:ident $geqrf:ident $gels:ident
        = $cgetrf:ident $cgetrs:ident $cgeqrf:ident $cgels:ident;)*) => {
        $(
            pub unsafe fn $getrf(
                handle: hipblasHandle_t,
                n: c_int,
                a: *mut $t,
                lda: c_int,
                ipiv: *mut c_int,
                info: *mut c_int,
            ) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                with_arrays(cu, h, &[a as u64], |d| {
                    // SAFETY: an array of one matrix, the caller's pivots and info.
                    convert::status(unsafe { (cu.$cgetrf)(h, n, d[0] as *const *mut $t, lda, ipiv, info, 1) })
                })
            }

            pub unsafe fn $getrs(
                handle: hipblasHandle_t,
                trans: Op,
                n: c_int,
                nrhs: c_int,
                a: *mut $t,
                lda: c_int,
                ipiv: *const c_int,
                b: *mut $t,
                ldb: c_int,
                info: *mut c_int,
            ) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let Some(trans) = operation(trans) else { return HIPBLAS_STATUS_INVALID_ENUM };
                with_arrays(cu, h, &[a as u64, b as u64], |d| {
                    let (a, b) = (d[0] as *const *mut $t, d[1] as *const *mut $t);
                    // SAFETY: arrays of one matrix each, the caller's pivots and (host) info.
                    convert::status(unsafe { (cu.$cgetrs)(h, trans, n, nrhs, a, lda, ipiv, b, ldb, info, 1) })
                })
            }

            pub unsafe fn $geqrf(
                handle: hipblasHandle_t,
                m: c_int,
                n: c_int,
                a: *mut $t,
                lda: c_int,
                tau: *mut $t,
                info: *mut c_int,
            ) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                with_arrays(cu, h, &[a as u64, tau as u64], |d| {
                    let (a, tau) = (d[0] as *const *mut $t, d[1] as *const *mut $t);
                    // SAFETY: arrays of one matrix and one vector, the caller's (host) info.
                    convert::status(unsafe { (cu.$cgeqrf)(h, m, n, a, lda, tau, info, 1) })
                })
            }

            pub unsafe fn $gels(
                handle: hipblasHandle_t,
                trans: Op,
                m: c_int,
                n: c_int,
                nrhs: c_int,
                a: *mut $t,
                lda: c_int,
                b: *mut $t,
                ldb: c_int,
                info: *mut c_int,
                device_info: *mut c_int,
            ) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let Some(trans) = operation(trans) else { return HIPBLAS_STATUS_INVALID_ENUM };
                with_arrays(cu, h, &[a as u64, b as u64], |d| {
                    let (a, b) = (d[0] as *const *mut $t, d[1] as *const *mut $t);
                    // SAFETY: arrays of one matrix each, the caller's (host) info and device info.
                    convert::status(unsafe {
                        (cu.$cgels)(h, trans, m, n, nrhs, a, lda, b, ldb, info, device_info, 1)
                    })
                })
            }
        )*
    };
}

lapack! {
    f32: hipblasSgetrf hipblasSgetrs hipblasSgeqrf hipblasSgels
        = cublasSgetrfBatched cublasSgetrsBatched cublasSgeqrfBatched cublasSgelsBatched;
    f64: hipblasDgetrf hipblasDgetrs hipblasDgeqrf hipblasDgels
        = cublasDgetrfBatched cublasDgetrsBatched cublasDgeqrfBatched cublasDgelsBatched;
    C32: hipblasCgetrf hipblasCgetrs hipblasCgeqrf hipblasCgels
        = cublasCgetrfBatched cublasCgetrsBatched cublasCgeqrfBatched cublasCgelsBatched;
    C64: hipblasZgetrf hipblasZgetrs hipblasZgeqrf hipblasZgels
        = cublasZgetrfBatched cublasZgetrsBatched cublasZgeqrfBatched cublasZgelsBatched;
}

/// Runs `call` with the handle's pointer mode set to host (for constants zlocm passes), and restores the mode.
fn host_pointers(cu: &Cublas, h: Cu, call: impl FnOnce() -> u32) -> u32 {
    let mut mode = 0;
    // SAFETY: the handle's cuBLAS handle; cuBLAS writes the mode.
    let s = convert::status(unsafe { (cu.cublasGetPointerMode_v2)(h, &mut mode) });
    if s != HIPBLAS_STATUS_SUCCESS {
        return s;
    }
    // SAFETY: the handle's cuBLAS handle.
    unsafe { (cu.cublasSetPointerMode_v2)(h, 0) };
    let s = call();
    // SAFETY: as above.
    unsafe { (cu.cublasSetPointerMode_v2)(h, mode) };
    s
}

macro_rules! trtri {
    ($($name:ident: $t:ty = $trsm:ident, $one:expr;)*) => {
        $(
            /// invA = A^-1 for triangular A: invA set to I, then A X = I solved in place.
            pub unsafe fn $name(
                handle: hipblasHandle_t,
                uplo: Fill,
                diag: Diag,
                n: c_int,
                a: *const $t,
                lda: c_int,
                inv: *mut $t,
                ldinv: c_int,
            ) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let (Some(fill), Some(unit)) = (fill_mode(uplo), diag_type(diag)) else {
                    return HIPBLAS_STATUS_INVALID_ENUM;
                };
                if n < 0 || lda < n.max(1) || ldinv < n.max(1) {
                    return HIPBLAS_STATUS_INVALID_VALUE;
                }
                if n == 0 {
                    return HIPBLAS_STATUS_SUCCESS;
                }
                let (Some(d), Ok(stream)) = (driver(), stream_of(cu, h)) else {
                    return HIPBLAS_STATUS_NOT_INITIALIZED;
                };
                static SET: OnceLock<Option<SetVector>> = OnceLock::new();
                let Some(set) = cu.function(&SET, c"cublasSetVectorAsync") else {
                    return HIPBLAS_STATUS_NOT_SUPPORTED;
                };
                let size = size_of::<$t>();
                let one: $t = $one;
                let ones = vec![one; n as usize];
                // SAFETY: n columns of n elements of the caller's invA zeroed, then its diagonal (a vector of
                // stride ldinv + 1) set from `ones`, which lives until the stream is waited for below.
                unsafe {
                    let words = n as usize * size / 4;
                    if (d.memset)(inv as u64, ldinv as usize * size, 0, words, n as usize, stream) != 0 {
                        return HIPBLAS_STATUS_EXECUTION_FAILED;
                    }
                    let (src, step) = (ones.as_ptr().cast(), ldinv + 1);
                    let s = convert::status(set(n, size as c_int, src, 1, inv.cast(), step, stream));
                    if s != HIPBLAS_STATUS_SUCCESS {
                        return s;
                    }
                }
                let s = host_pointers(cu, h, || {
                    let (left, n_op) = (nv::blas::SIDE_LEFT, nv::op::N);
                    // SAFETY: the caller's A, and invA (I) solved in place.
                    convert::status(unsafe { (cu.$trsm)(h, left, fill, n_op, unit, n, n, &one, a, lda, inv, ldinv) })
                });
                // SAFETY: the stream that read `ones`.
                unsafe { (d.sync)(stream) };
                s
            }
        )*
    };
}

/// `cublasSetVectorAsync`.
type SetVector =
    unsafe extern "C" fn(c_int, c_int, *const c_void, c_int, *mut c_void, c_int, *mut c_void) -> nv::Status;

trtri! {
    hipblasStrtri: f32 = cublasStrsm_v2, 1.0;
    hipblasDtrtri: f64 = cublasDtrsm_v2, 1.0;
    hipblasCtrtri: C32 = cublasCtrsm_v2, C32 { x: 1.0, y: 0.0 };
    hipblasZtrtri: C64 = cublasZtrsm_v2, C64 { x: 1.0, y: 0.0 };
}

/// cuBLAS's packed / full conversions and the complex symmetric rank-1 update spr is made of.
type Tpttr<T> = unsafe extern "C" fn(Cu, u32, c_int, *const T, *mut T, c_int) -> nv::Status;
type Trttp<T> = unsafe extern "C" fn(Cu, u32, c_int, *const T, c_int, *mut T) -> nv::Status;
type Syr<T> = unsafe extern "C" fn(Cu, u32, c_int, *const T, *const T, c_int, *mut T, c_int) -> nv::Status;

macro_rules! spr {
    ($($name:ident, $name64:ident: $t:ty = $tpttr:literal, $syr:literal, $trttp:literal;)*) => {
        $(
            /// AP = alpha x x^T + AP, AP a packed symmetric (not Hermitian) matrix: on the full matrix.
            pub unsafe fn $name(
                handle: hipblasHandle_t,
                uplo: Fill,
                n: c_int,
                alpha: *const $t,
                x: *const $t,
                incx: c_int,
                ap: *mut $t,
            ) -> hipblasStatus_t::Type {
                static TPTTR: OnceLock<Option<Tpttr<$t>>> = OnceLock::new();
                static SYR: OnceLock<Option<Syr<$t>>> = OnceLock::new();
                static TRTTP: OnceLock<Option<Trttp<$t>>> = OnceLock::new();
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let Some(fill) = fill_mode(uplo) else { return HIPBLAS_STATUS_INVALID_ENUM };
                if n < 0 || incx == 0 {
                    return HIPBLAS_STATUS_INVALID_VALUE;
                }
                if n == 0 {
                    return HIPBLAS_STATUS_SUCCESS;
                }
                let (Some(tpttr), Some(syr), Some(trttp)) =
                    (cu.function(&TPTTR, $tpttr), cu.function(&SYR, $syr), cu.function(&TRTTP, $trttp))
                else {
                    return HIPBLAS_STATUS_NOT_SUPPORTED;
                };
                let (Some(d), Ok(stream)) = (driver(), stream_of(cu, h)) else {
                    return HIPBLAS_STATUS_NOT_INITIALIZED;
                };
                let full = match Scratch::new(n as usize * n as usize * size_of::<$t>()) {
                    Ok(m) => m,
                    Err(s) => return s,
                };
                let a = full.0 as *mut $t;
                // SAFETY: the caller's AP and x, the n x n scratch matrix between them.
                let s = unsafe {
                    match convert::status(tpttr(h, fill, n, ap, a, n)) {
                        HIPBLAS_STATUS_SUCCESS => match convert::status(syr(h, fill, n, alpha, x, incx, a, n)) {
                            HIPBLAS_STATUS_SUCCESS => convert::status(trttp(h, fill, n, a, n, ap)),
                            e => e,
                        },
                        e => e,
                    }
                };
                // SAFETY: the stream that used the scratch matrix.
                unsafe { (d.sync)(stream) };
                s
            }

            pub unsafe fn $name64(
                handle: hipblasHandle_t,
                uplo: Fill,
                n: i64,
                alpha: *const $t,
                x: *const $t,
                incx: i64,
                ap: *mut $t,
            ) -> hipblasStatus_t::Type {
                let (Ok(n), Ok(incx)) = (c_int::try_from(n), c_int::try_from(incx)) else {
                    return HIPBLAS_STATUS_NOT_SUPPORTED;
                };
                // SAFETY: the caller's arguments, in range.
                unsafe { $name(handle, uplo, n, alpha, x, incx, ap) }
            }
        )*
    };
}

spr! {
    hipblasCspr, hipblasCspr_64: C32 = c"cublasCtpttr", c"cublasCsyr_v2", c"cublasCtrttp";
    hipblasZspr, hipblasZspr_64: C64 = c"cublasZtpttr", c"cublasZsyr_v2", c"cublasZtrttp";
}

// trsm with an untyped interface: the type is computeType; invA (rocBLAS's precomputed inverse blocks) is a
// speed hint, not used.

macro_rules! by_type {
    ($ty:expr, |$t:ident, $f:ident, $fb:ident| $body:expr) => {
        match $ty {
            HIP_R_32F => {
                type $t = f32;
                let ($f, $fb) = (|c: &Cublas| c.cublasStrsm_v2, |c: &Cublas| c.cublasStrsmBatched);
                $body
            }
            HIP_R_64F => {
                type $t = f64;
                let ($f, $fb) = (|c: &Cublas| c.cublasDtrsm_v2, |c: &Cublas| c.cublasDtrsmBatched);
                $body
            }
            HIP_C_32F => {
                type $t = C32;
                let ($f, $fb) = (|c: &Cublas| c.cublasCtrsm_v2, |c: &Cublas| c.cublasCtrsmBatched);
                $body
            }
            HIP_C_64F => {
                type $t = C64;
                let ($f, $fb) = (|c: &Cublas| c.cublasZtrsm_v2, |c: &Cublas| c.cublasZtrsmBatched);
                $body
            }
            _ => HIPBLAS_STATUS_NOT_SUPPORTED,
        }
    };
}

/// The converted side, fill, operation and diagonal, or the status to return.
fn trsm_modes(side: Side, uplo: Fill, trans: Op, diag: Diag) -> Result<(u32, u32, u32, u32), u32> {
    match (side_mode(side), fill_mode(uplo), operation(trans), diag_type(diag)) {
        (Some(s), Some(f), Some(t), Some(d)) => Ok((s, f, t, d)),
        _ => Err(HIPBLAS_STATUS_INVALID_ENUM),
    }
}

pub unsafe fn hipblasTrsmEx(
    handle: hipblasHandle_t,
    side: Side,
    uplo: Fill,
    trans: Op,
    diag: Diag,
    m: c_int,
    n: c_int,
    alpha: *const c_void,
    a: *mut c_void,
    lda: c_int,
    b: *mut c_void,
    ldb: c_int,
    _inv: *const c_void,
    _inv_size: c_int,
    compute: Ty,
) -> hipblasStatus_t::Type {
    let (cu, h) = match prepare(handle) {
        Ok(p) => p,
        Err(s) => return s,
    };
    let (s, f, t, d) = match trsm_modes(side, uplo, trans, diag) {
        Ok(m) => m,
        Err(e) => return e,
    };
    by_type!(compute, |T, trsm, _batched| {
        // SAFETY: the caller's operands, of type T.
        convert::status(unsafe {
            trsm(cu)(h, s, f, t, d, m, n, alpha.cast::<T>(), a.cast::<T>(), lda, b.cast::<T>(), ldb)
        })
    })
}

pub unsafe fn hipblasTrsmBatchedEx(
    handle: hipblasHandle_t,
    side: Side,
    uplo: Fill,
    trans: Op,
    diag: Diag,
    m: c_int,
    n: c_int,
    alpha: *const c_void,
    a: *mut c_void,
    lda: c_int,
    b: *mut c_void,
    ldb: c_int,
    count: c_int,
    _inv: *const c_void,
    _inv_size: c_int,
    compute: Ty,
) -> hipblasStatus_t::Type {
    let (cu, h) = match prepare(handle) {
        Ok(p) => p,
        Err(s) => return s,
    };
    let (s, f, t, d) = match trsm_modes(side, uplo, trans, diag) {
        Ok(m) => m,
        Err(e) => return e,
    };
    by_type!(compute, |T, _trsm, batched| {
        let (a, b) = (a as *const *const T, b as *const *mut T);
        // SAFETY: the caller's arrays of operands, of type T.
        convert::status(unsafe { batched(cu)(h, s, f, t, d, m, n, alpha.cast::<T>(), a, lda, b, ldb, count) })
    })
}

pub unsafe fn hipblasTrsmStridedBatchedEx(
    handle: hipblasHandle_t,
    side: Side,
    uplo: Fill,
    trans: Op,
    diag: Diag,
    m: c_int,
    n: c_int,
    alpha: *const c_void,
    a: *mut c_void,
    lda: c_int,
    stride_a: hipblasStride,
    b: *mut c_void,
    ldb: c_int,
    stride_b: hipblasStride,
    count: c_int,
    _inv: *const c_void,
    _inv_size: c_int,
    _stride_inv: hipblasStride,
    compute: Ty,
) -> hipblasStatus_t::Type {
    let (cu, h) = match prepare(handle) {
        Ok(p) => p,
        Err(s) => return s,
    };
    let (s, f, t, d) = match trsm_modes(side, uplo, trans, diag) {
        Ok(m) => m,
        Err(e) => return e,
    };
    by_type!(compute, |T, trsm, _batched| {
        for k in 0..count.max(0) as isize {
            let (ak, bk) = (
                a.cast::<T>().wrapping_offset(k * stride_a as isize),
                b.cast::<T>().wrapping_offset(k * stride_b as isize),
            );
            // SAFETY: batch k's operands, of type T.
            let r = convert::status(unsafe { trsm(cu)(h, s, f, t, d, m, n, alpha.cast::<T>(), ak, lda, bk, ldb) });
            if r != HIPBLAS_STATUS_SUCCESS {
                return r;
            }
        }
        HIPBLAS_STATUS_SUCCESS
    })
}
