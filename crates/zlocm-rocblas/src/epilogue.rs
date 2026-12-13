//! rocBLAS's half and bfloat16 GEMMs with Tensile's epilogue (`kernels/epilogue.cu`): cuBLAS computes the sums
//! (alpha 1, beta 0) in single precision into the handle's device memory, and a kernel applies alpha and beta as
//! Tensile's gfx950 kernels do and writes D (C read only when beta is not 0). The sums take at most [`BUDGET`]
//! bytes: batches, or column panels of one batch, at a time. Where the handle cannot lend them, [`direct`] computes
//! the whole product on a tensor-core kernel with the same epilogue in registers, needing no memory.
#![allow(clippy::missing_safety_doc)]

use crate::cublas::{self, Cu};
use crate::gemm::Gemm;
use crate::generic::{self, Op, Sc, ty};
use crate::handle::Handle;
use std::ffi::c_void;
use zlocm_kernels::{Kernels, args};
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_operation_::*;
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/epilogue.fatbin")));

/// Bytes of the handle's memory the sums take at most.
pub const BUDGET: usize = 32 << 20;

/// Whether `g` is a half or bfloat16 product (half or single compute) this path takes.
pub fn takes(g: &Gemm) -> bool {
    matches!(g.a_type, rocblas_datatype_f16_r | rocblas_datatype_bf16_r)
        && matches!(g.compute, rocblas_datatype_f16_r | rocblas_datatype_f32_r)
        && g.m > 0
        && g.n > 0
        && g.batch > 0
}

/// Bytes of workspace `g` borrows: its sums up to [`BUDGET`] (whole batches when they fit), and an array of
/// pointers for arrays of pointers; `None` when an array-of-pointers batch does not fit.
pub fn workspace(g: &Gemm) -> Option<usize> {
    let (per, batch) = ((g.m * g.n * 4) as usize, g.batch as usize);
    if g.arrays {
        let nb = (BUDGET / (per + 8)).min(batch);
        return (nb > 0).then_some(nb * (per + 8));
    }
    Some((per * batch).min(BUDGET.max(g.m as usize * 4)))
}

/// D = alpha op(A) op(B) + beta C with Tensile's epilogue, `work` (`size` bytes, from [`workspace`]) holding the
/// sums.
///
/// # Safety
/// `g`'s operands are the caller's, checked; `work` holds `size` bytes of device memory.
pub unsafe fn run(g: &Gemm, h: &Handle, algo: i32, work: u64, size: usize) -> rocblas_status {
    let cu_op = |t| match t {
        rocblas_operation_none => 0u32,
        rocblas_operation_transpose => 1,
        _ => 2,
    };
    let (Some(at), Some(dt)) = (generic::of_datatype(g.a_type), generic::of_datatype(g.d_type)) else {
        return rocblas_status_not_implemented;
    };
    let ct = generic::of_datatype(g.c_type).unwrap_or(dt);
    let cu_in = if g.a_type == rocblas_datatype_f16_r { 2u32 } else { 14 }; // CUDA_R_16F, CUDA_R_16BF
    let hpa = g.compute == rocblas_datatype_f32_r;
    let st = if hpa { ty::S } else { ty::H };
    // SAFETY: the caller's scalars, of the compute type.
    let (alpha, beta) = unsafe { (Sc::of(h, g.alpha, 0, st), Sc::of(h, g.beta, 0, st)) };
    let (ta, tb) = (cu_op(g.ta), cu_op(g.tb));
    let es = generic::esize(at);
    let (m, n, k) = (g.m, g.n, g.k);
    let per = m * n * 4;
    let mode = |p: u32| cublas::cublas!(cublasSetPointerMode_v2(h.cublas, p) as fn(Cu, u32));
    let s = mode(0);
    if s != rocblas_status_success {
        return s;
    }
    let (one, zero) = (1f32, 0f32);
    let (one, zero): (*const c_void, *const c_void) = ((&one as *const f32).cast(), (&zero as *const f32).cast());
    let mut s = rocblas_status_success;
    let shape = |cols: i64, nb: i64| generic::elementwise(m * cols, nb);
    if g.arrays {
        let nb_max = (size as i64 / (per + 8)).max(1);
        let ptrs = work + (nb_max * per) as u64;
        let mut b0 = 0;
        while b0 < g.batch && s == rocblas_status_success {
            let nb = (g.batch - b0).min(nb_max);
            let off = |p: *const c_void| p.wrapping_byte_offset((b0 * 8) as isize);
            // SAFETY: the pointer array kernel's parameters, in the workspace.
            s = unsafe { KERNELS.launch("zl_pointer_array", shape(1, 1), h.stream, &args![work, per, ptrs, nb]) }
                .map_or_else(crate::handle::cuda_status, |()| rocblas_status_success);
            if s != rocblas_status_success {
                break;
            }
            s = cublas::cublas!(cublasGemmBatchedEx_64(
                h.cublas,
                ta,
                tb,
                m,
                n,
                k,
                one,
                off(g.a),
                cu_in,
                g.lda,
                off(g.b),
                cu_in,
                g.ldb,
                zero,
                ptrs as *const c_void,
                0u32,
                m,
                nb,
                68u32,
                algo
            )
                as fn(
                    Cu,
                    u32,
                    u32,
                    i64,
                    i64,
                    i64,
                    *const c_void,
                    *const c_void,
                    u32,
                    i64,
                    *const c_void,
                    u32,
                    i64,
                    *const c_void,
                    *const c_void,
                    u32,
                    i64,
                    i64,
                    u32,
                    i32,
                ));
            if s == rocblas_status_success {
                let acc = Op::strided(work as *const c_void, 0, m, m * n, ty::S);
                let (c, d) = (Op::array(off(g.c), 0, g.ldc, ct), Op::array(off(g.d.cast_const()), 0, g.ldd, dt));
                // SAFETY: the epilogue's parameters.
                s = unsafe { epilogue(h, hpa, m, n, alpha, beta, acc, c, d, nb, shape(n, nb)) };
            }
            b0 += nb;
        }
    } else {
        // Whole batches when one fits, else column panels of one batch.
        let (nb_max, cols) =
            if per <= size as i64 { (size as i64 / per, n) } else { (1, (size as i64 / (m * 4)).max(1)) };
        let mut b0 = 0;
        while b0 < g.batch && s == rocblas_status_success {
            let nb = (g.batch - b0).min(nb_max);
            let mut c0 = 0;
            while c0 < n && s == rocblas_status_success {
                let nc = (n - c0).min(cols);
                let a = g.a.wrapping_byte_offset((b0 * g.sa * es) as isize);
                let bcol = if g.tb == rocblas_operation_none { c0 * g.ldb } else { c0 };
                let b = g.b.wrapping_byte_offset(((b0 * g.sb + bcol) * es) as isize);
                s = cublas::cublas!(cublasGemmStridedBatchedEx_64(
                    h.cublas,
                    ta,
                    tb,
                    m,
                    nc,
                    k,
                    one,
                    a,
                    cu_in,
                    g.lda,
                    g.sa,
                    b,
                    cu_in,
                    g.ldb,
                    g.sb,
                    zero,
                    work as *const c_void,
                    0u32,
                    m,
                    m * nc,
                    nb,
                    68u32,
                    algo
                )
                    as fn(
                        Cu,
                        u32,
                        u32,
                        i64,
                        i64,
                        i64,
                        *const c_void,
                        *const c_void,
                        u32,
                        i64,
                        i64,
                        *const c_void,
                        u32,
                        i64,
                        i64,
                        *const c_void,
                        *const c_void,
                        u32,
                        i64,
                        i64,
                        i64,
                        u32,
                        i32,
                    ));
                if s == rocblas_status_success {
                    let acc = Op::strided(work as *const c_void, 0, m, m * nc, ty::S);
                    let c = Op::strided(g.c, b0 * g.sc + c0 * g.ldc, g.ldc, g.sc, ct);
                    let d = Op::strided(g.d.cast_const(), b0 * g.sd + c0 * g.ldd, g.ldd, g.sd, dt);
                    // SAFETY: the epilogue's parameters.
                    s = unsafe { epilogue(h, hpa, m, nc, alpha, beta, acc, c, d, nb, shape(nc, nb)) };
                }
                c0 += nc;
            }
            b0 += nb;
        }
    }
    let r = mode(u32::from(h.pointer_mode != 0));
    if s != rocblas_status_success { s } else { r }
}

#[allow(clippy::too_many_arguments)]
unsafe fn epilogue(
    h: &Handle,
    hpa: bool,
    m: i64,
    n: i64,
    alpha: Sc,
    beta: Sc,
    acc: Op,
    c: Op,
    d: Op,
    batch: i64,
    shape: zlocm_kernels::Shape,
) -> rocblas_status {
    let hpa = i32::from(hpa);
    // SAFETY: zl_gemm_epilogue's parameters.
    unsafe { KERNELS.launch("zl_gemm_epilogue", shape, h.stream, &args![hpa, m, n, alpha, beta, acc, c, d, batch]) }
        .map_or_else(crate::handle::cuda_status, |()| rocblas_status_success)
}

/// D = alpha op(A) op(B) + beta C with Tensile's epilogue on zlocm's tensor-core kernel (`zl_gemm_tensile_*`):
/// single-precision sums in registers, no memory beyond the operands.
///
/// # Safety
/// `g`'s operands are the caller's, checked.
pub unsafe fn direct(g: &Gemm, h: &Handle) -> rocblas_status {
    let (Some(at), Some(dt)) = (generic::of_datatype(g.a_type), generic::of_datatype(g.d_type)) else {
        return rocblas_status_not_implemented;
    };
    let ct = generic::of_datatype(g.c_type).unwrap_or(dt);
    let hpa = g.compute == rocblas_datatype_f32_r;
    let st = if hpa { ty::S } else { ty::H };
    // SAFETY: the caller's scalars, of the compute type.
    let (alpha, beta) = unsafe { (Sc::of(h, g.alpha, 0, st), Sc::of(h, g.beta, 0, st)) };
    let op = |t| i32::from(t != rocblas_operation_none);
    let (ta, tb) = (op(g.ta), op(g.tb));
    let (a, b, c, d) = if g.arrays {
        (
            Op::array(g.a, 0, g.lda, at),
            Op::array(g.b, 0, g.ldb, at),
            Op::array(g.c, 0, g.ldc, ct),
            Op::array(g.d.cast_const(), 0, g.ldd, dt),
        )
    } else {
        (
            Op::strided(g.a, 0, g.lda, g.sa, at),
            Op::strided(g.b, 0, g.ldb, g.sb, at),
            Op::strided(g.c, 0, g.ldc, g.sc, ct),
            Op::strided(g.d.cast_const(), 0, g.ldd, g.sd, dt),
        )
    };
    let name = if g.a_type == rocblas_datatype_bf16_r { "zl_gemm_tensile_bf" } else { "zl_gemm_tensile_h" };
    let (m, n, k, batch) = (g.m, g.n, g.k, g.batch);
    let shape = zlocm_kernels::Shape {
        grid: ((n as u64).div_ceil(128) as u32, (m as u64).div_ceil(128).min(65535) as u32, batch.min(65535) as u32),
        block: (256, 1, 1),
        shared: 0,
    };
    let hpa = i32::from(hpa);
    // SAFETY: the kernel's parameters: the caller's operands.
    unsafe { KERNELS.launch(name, shape, h.stream, &args![hpa, ta, tb, m, n, k, alpha, beta, a, b, c, d, batch]) }
        .map_or_else(crate::handle::cuda_status, |()| rocblas_status_success)
}

/// Whether `g` is a half product with a half compute type (hgemm, gemm_ex's f16 compute), which Tensile's gfx950
/// `HB` kernels compute with half sums ([`hb`]).
pub fn half_sums(g: &Gemm) -> bool {
    g.a_type == rocblas_datatype_f16_r && g.compute == rocblas_datatype_f16_r && g.m > 0 && g.n > 0 && g.batch > 0
}

/// D = alpha op(A) op(B) + beta C as Tensile's gfx950 `HB` kernels compute it (`zl_gemm_hb`): each element's
/// products summed in half in k order (fused multiply-adds), then Tensile's half epilogue.
///
/// # Safety
/// `g`'s operands are the caller's, checked.
pub unsafe fn hb(g: &Gemm, h: &Handle) -> rocblas_status {
    let ht = ty::H;
    // SAFETY: the caller's half scalars.
    let (alpha, beta) = unsafe { (Sc::of(h, g.alpha, 0, ht), Sc::of(h, g.beta, 0, ht)) };
    let op = |t| i32::from(t != rocblas_operation_none);
    let (a, b, c, d) = if g.arrays {
        (
            Op::array(g.a, 0, g.lda, ht),
            Op::array(g.b, 0, g.ldb, ht),
            Op::array(g.c, 0, g.ldc, ht),
            Op::array(g.d.cast_const(), 0, g.ldd, ht),
        )
    } else {
        (
            Op::strided(g.a, 0, g.lda, g.sa, ht),
            Op::strided(g.b, 0, g.ldb, g.sb, ht),
            Op::strided(g.c, 0, g.ldc, g.sc, ht),
            Op::strided(g.d.cast_const(), 0, g.ldd, g.sd, ht),
        )
    };
    let (m, n, k, batch) = (g.m, g.n, g.k, g.batch);
    let shape = zlocm_kernels::Shape {
        grid: ((n as u64).div_ceil(64) as u32, (m as u64).div_ceil(64).min(65535) as u32, batch.min(65535) as u32),
        block: (256, 1, 1),
        shared: 0,
    };
    let (ta, tb) = (op(g.ta), op(g.tb));
    // SAFETY: the kernel's parameters: the caller's operands.
    unsafe { KERNELS.launch("zl_gemm_hb", shape, h.stream, &args![ta, tb, m, n, k, alpha, beta, a, b, c, d, batch]) }
        .map_or_else(crate::handle::cuda_status, |()| rocblas_status_success)
}
