//! rocBLAS's mixed-precision GEMMs (`rocblas_gemm_ex`, `_batched_ex`, `_strided_batched_ex`, and their `_64` forms)
//! on cuBLAS's `cublasGemmStridedBatchedEx_64` and `cublasGemmBatchedEx_64`, with rocBLAS's argument checks and its
//! separate output D (C copied to D first, cuBLAS then updating D in place); int8 products of shapes cuBLAS refuses
//! run on zlocm's kernel. Half products with a half compute type run on zlocm's kernel with half sums, as the
//! Tensile kernels rocBLAS picks for them on gfx950 compute (`epilogue::hb`). In a capture of the stream int8 products
//! are zlocm's kernel's (cuBLAS refusing a shape would invalidate the capture).
//!
//! The solutions are AMD's (`real`): `rocblas_gemm_*ex_get_solutions` lists, and a product given a solution index
//! checks it with, ROCm's own rocBLAS on gfx950 (`rocblas_gemm_flags_check_solution_index` only checks it), and with
//! the handle's fitness query set a GEMM answers it there and computes nothing, as rocBLAS does; the product itself
//! is cuBLAS's (its default algorithm) whatever solution was named. `ZLOCM_TENSILE=1` runs the GEMMs on ROCm's own
//! library instead. Where ROCm has no library (gfx1250) the solutions are cuBLAS's algorithms: 1 to 24 are
//! `CUBLAS_GEMM_ALGO0` to `ALGO23`, 0 and the negative ones its default.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::convert::{datatype, elem_size, operation};
use crate::cublas::{self, Cu, compute};
use crate::handle::Handle;
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_gemm_algo_::*;
use zlocm_rocblas_sys::rocblas_gemm_flags_::*;
use zlocm_rocblas_sys::rocblas_operation_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

/// The solutions `rocblas_gemm_ex_get_solutions` lists where ROCm has no library: 1 to `SOLUTIONS`, cuBLAS's
/// algorithms 0 to 23.
pub const SOLUTIONS: i32 = 24;

/// A GEMM as rocBLAS's `_ex` functions take it; with `arrays`, a, b, c and d are arrays of `batch` pointers.
#[derive(Clone, Copy)]
pub struct Gemm {
    pub ta: rocblas_operation,
    pub tb: rocblas_operation,
    pub m: i64,
    pub n: i64,
    pub k: i64,
    pub alpha: *const c_void,
    pub a: *const c_void,
    pub a_type: rocblas_datatype,
    pub lda: i64,
    pub sa: i64,
    pub b: *const c_void,
    pub b_type: rocblas_datatype,
    pub ldb: i64,
    pub sb: i64,
    pub beta: *const c_void,
    pub c: *const c_void,
    pub c_type: rocblas_datatype,
    pub ldc: i64,
    pub sc: i64,
    pub d: *mut c_void,
    pub d_type: rocblas_datatype,
    pub ldd: i64,
    pub sd: i64,
    pub batch: i64,
    pub compute: rocblas_datatype,
    pub arrays: bool,
}

/// The value (real and imaginary parts) of the host scalar `p` of type `t`.
///
/// # Safety
/// `p` points at a `t`.
pub unsafe fn host_value(p: *const c_void, t: rocblas_datatype) -> (f64, f64) {
    // SAFETY: the caller's.
    unsafe {
        match t {
            rocblas_datatype_f16_r => (f64::from(crate::log::half(*p.cast::<u16>(), false)), 0.),
            rocblas_datatype_bf16_r => (f64::from(crate::log::half(*p.cast::<u16>(), true)), 0.),
            rocblas_datatype_f32_r => (f64::from(*p.cast::<f32>()), 0.),
            rocblas_datatype_f64_r => (*p.cast::<f64>(), 0.),
            rocblas_datatype_i32_r => (f64::from(*p.cast::<i32>()), 0.),
            rocblas_datatype_f32_c => (f64::from(*p.cast::<f32>()), f64::from(*p.cast::<f32>().add(1))),
            rocblas_datatype_f64_c => (*p.cast::<f64>(), *p.cast::<f64>().add(1)),
            _ => (f64::NAN, 0.),
        }
    }
}

impl Gemm {
    /// cuBLAS's compute type for the types rocBLAS's gemm_ex takes, else `None`.
    pub fn compute_type(&self) -> Option<u32> {
        let (a, b, c, d, t) = (self.a_type, self.b_type, self.c_type, self.d_type, self.compute);
        if a != b || c != d {
            return None;
        }
        Some(match (a, c, t) {
            (rocblas_datatype_f64_r, rocblas_datatype_f64_r, rocblas_datatype_f64_r) => compute::C64F,
            (rocblas_datatype_f32_r, rocblas_datatype_f32_r, rocblas_datatype_f32_r) => compute::C32F,
            (rocblas_datatype_f16_r, rocblas_datatype_f16_r, rocblas_datatype_f16_r) => compute::C16F,
            (rocblas_datatype_f16_r, rocblas_datatype_f16_r | rocblas_datatype_f32_r, rocblas_datatype_f32_r) => {
                compute::C32F
            }
            (rocblas_datatype_bf16_r, rocblas_datatype_bf16_r | rocblas_datatype_f32_r, rocblas_datatype_f32_r) => {
                compute::C32F
            }
            (rocblas_datatype_i8_r, rocblas_datatype_i32_r, rocblas_datatype_i32_r) => compute::C32I,
            (rocblas_datatype_f32_c, rocblas_datatype_f32_c, rocblas_datatype_f32_c) => compute::C32F,
            (rocblas_datatype_f64_c, rocblas_datatype_f64_c, rocblas_datatype_f64_c) => compute::C64F,
            _ => return None,
        })
    }

    /// rocBLAS's argument checks (`rocblas_gemm_ex_arg_check`): `Err` with the status to return, `success` for a
    /// quick return and `size_unchanged` in a device memory size query.
    ///
    /// # Safety
    /// In host pointer mode, alpha and beta are null or point at the compute type.
    pub unsafe fn check(&self, h: &Handle, get_solutions: bool) -> Result<(), rocblas_status> {
        let trans = |t| {
            matches!(t, rocblas_operation_none | rocblas_operation_transpose | rocblas_operation_conjugate_transpose)
        };
        if !trans(self.ta) || !trans(self.tb) {
            return Err(rocblas_status_invalid_value);
        }
        if self.m < 0 || self.n < 0 || self.k < 0 || self.batch < 0 {
            return Err(rocblas_status_invalid_size);
        }
        let (ka, kb) = (
            if self.ta == rocblas_operation_none { self.m } else { self.k },
            if self.tb == rocblas_operation_none { self.k } else { self.n },
        );
        if self.ldc < self.m || self.ldd < self.m || self.lda < ka || self.ldb < kb {
            return Err(rocblas_status_invalid_size);
        }
        if self.m == 0 || self.n == 0 || self.batch == 0 {
            return Err(rocblas_status_success);
        }
        if h.query {
            return Err(rocblas_status_size_unchanged);
        }
        if (self.k != 0 && self.alpha.is_null()) || self.beta.is_null() || (self.d.is_null() && !get_solutions) {
            return Err(rocblas_status_invalid_pointer);
        }
        let host = h.pointer_mode == 0;
        // SAFETY: the caller's host scalars.
        if !get_solutions && host && self.c.is_null() && unsafe { host_value(self.beta, self.compute) } != (0., 0.) {
            return Err(rocblas_status_invalid_pointer);
        }
        if !get_solutions
            && host
            && self.k != 0
            && (self.a.is_null() || self.b.is_null())
            // SAFETY: as above.
            && unsafe { host_value(self.alpha, self.compute) } != (0., 0.)
        {
            return Err(rocblas_status_invalid_pointer);
        }
        if std::ptr::eq(self.c, self.d) {
            if self.ldc != self.ldd {
                return Err(rocblas_status_invalid_size);
            }
            if self.c_type != self.d_type {
                return Err(rocblas_status_invalid_value);
            }
        }
        Ok(())
    }

    /// Copies C to D, every batch in one launch (nothing when they are the same, or when beta is 0 on the host and
    /// cuBLAS will not read them): cuBLAS's GEMM reads and writes one matrix, where rocBLAS's reads C and writes D.
    unsafe fn copy_c(&self, h: &Handle) -> rocblas_status {
        if self.c.is_null() || std::ptr::eq(self.c, self.d) {
            return rocblas_status_success;
        }
        // SAFETY: the host beta of the compute type.
        if h.pointer_mode == 0 && unsafe { host_value(self.beta, self.compute) } == (0., 0.) {
            return rocblas_status_success;
        }
        let es = elem_size(self.c_type) as i64;
        let (width, rows) = ((self.m * es) as usize, self.n as usize);
        if self.arrays {
            if self.batch == 0 || width == 0 || rows == 0 {
                return rocblas_status_success;
            }
            // The arrays are read on the device, so the copy waits for nothing and can be captured.
            let (src, dst, sp, dp) = (self.c as u64, self.d as u64, self.ldc * es, self.ldd * es);
            let (w, r, batch) = (width as i64, rows as i64, self.batch);
            let threads = (w * r).min(1 << 16) as u64;
            let shape = Shape {
                grid: (threads.div_ceil(256) as u32, batch.min(65535) as u32, 1),
                block: (256, 1, 1),
                shared: 0,
            };
            // SAFETY: copy_batched_2d's parameters; arrays of `batch` pointers to the caller's matrices.
            return unsafe { kernels::launch(h, "copy_batched_2d", shape, &args![src, sp, dst, dp, w, r, batch]) };
        }
        // Every batch in one launch, exactly (int32 through double, half and bfloat16 through single).
        let Some(t) = crate::generic::of_datatype(self.c_type) else { return rocblas_status_not_implemented };
        let ex = match t {
            crate::generic::ty::I32 => crate::generic::ty::D,
            crate::generic::ty::H | crate::generic::ty::B => crate::generic::ty::S,
            t => t,
        };
        let op = |p: *const c_void, ld: i64, s: i64| crate::generic::Op::strided(p, 0, ld, s, t);
        crate::generic::copy_matrix(
            h,
            ex,
            self.m,
            self.n,
            op(self.c, self.ldc, self.sc),
            op(self.d, self.ldd, self.sd),
            self.batch,
        )
    }

    /// D = alpha op(A) op(B) + beta C, with cuBLAS's algorithm `algo`; the arguments checked.
    ///
    /// Half products with a half compute type (hgemm, gemm_ex's f16 compute) accumulate in single precision, as
    /// rocBLAS's MFMA kernels do (gfx950's f16 MFMA instructions accumulate into f32): cuBLAS's single compute type,
    /// alpha and beta converted to single (on the host, or into `scalars`, 8 bytes of the handle's device memory, in
    /// device pointer mode).
    pub unsafe fn run(&self, h: &Handle, algo: i32, scalars: u64) -> rocblas_status {
        let Some(mut ct) = self.compute_type() else { return rocblas_status_not_implemented };
        let (mut alpha, mut beta) = (self.alpha, self.beta);
        let host_scalars: [f32; 2];
        if ct == compute::C16F {
            ct = compute::C32F;
            if h.pointer_mode == 0 {
                // SAFETY: the caller's half scalars on the host.
                host_scalars = unsafe {
                    [crate::log::half(*alpha.cast::<u16>(), false), crate::log::half(*beta.cast::<u16>(), false)]
                };
                alpha = host_scalars.as_ptr().cast();
                // SAFETY: the second of the two.
                beta = unsafe { host_scalars.as_ptr().add(1) }.cast();
            } else {
                let shape = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1, 1, 1), shared: 0 };
                // SAFETY: the caller's device scalars and the handle's 8 bytes.
                let s = unsafe { kernels::launch(h, "half_scalars", shape, &args![alpha, beta, scalars]) };
                if s != rocblas_status_success {
                    return s;
                }
                (alpha, beta) = (scalars as *const c_void, (scalars + 4) as *const c_void);
            }
        }
        let (Some(ta), Some(tb)) = (operation(self.ta), operation(self.tb)) else {
            return rocblas_status_invalid_value;
        };
        let (Some(at), Some(bt), Some(dt)) = (datatype(self.a_type), datatype(self.b_type), datatype(self.d_type))
        else {
            return rocblas_status_not_implemented;
        };
        // SAFETY: the caller's operands.
        let s = unsafe { self.copy_c(h) };
        if s != rocblas_status_success {
            return s;
        }
        // cuBLAS refusing an int8 shape invalidates a capture of the stream: there the int8 GEMM is zlocm's (exact
        // either way).
        if ct == compute::C32I && h.capturing() == Ok(true) {
            // SAFETY: as above.
            return unsafe { self.int8(h) };
        }
        let s = if self.arrays {
            cublas::cublas!(cublasGemmBatchedEx_64(
                h.cublas, ta, tb, self.m, self.n, self.k, alpha, self.a, at, self.lda, self.b, bt, self.ldb, beta,
                self.d, dt, self.ldd, self.batch, ct, algo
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
                    *mut c_void,
                    u32,
                    i64,
                    i64,
                    u32,
                    i32,
                ))
        } else {
            cublas::cublas!(cublasGemmStridedBatchedEx_64(
                h.cublas, ta, tb, self.m, self.n, self.k, alpha, self.a, at, self.lda, self.sa, self.b, bt, self.ldb,
                self.sb, beta, self.d, dt, self.ldd, self.sd, self.batch, ct, algo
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
                    *mut c_void,
                    u32,
                    i64,
                    i64,
                    i64,
                    u32,
                    i32,
                ))
        };
        if s == rocblas_status_not_implemented && ct == compute::C32I {
            crate::log::internal("rocblas_gemm_ex: int8 GEMM on zlocm's kernel (cuBLAS does not take its shape)");
            // SAFETY: as above.
            return unsafe { self.int8(h) };
        }
        s
    }

    /// The int8 GEMM on zlocm's tiled GEMM kernel (the generic one: products and sums exact in double, as
    /// rocBLAS's int32 accumulation short of overflow), C already copied to D.
    unsafe fn int8(&self, h: &Handle) -> rocblas_status {
        use crate::generic::{self, Op, Sc, Shape as S, ty};
        let op = |t| match t {
            rocblas_operation_none => 0,
            rocblas_operation_transpose => 1,
            _ => 2,
        };
        let operand = |p: *const c_void, ld: i64, s: i64, t: i32| {
            if self.arrays { Op::array(p, 0, ld, t) } else { Op::strided(p, 0, ld, s, t) }
        };
        // SAFETY: int32 scalars, on the host in host pointer mode.
        let (alpha, beta) = unsafe { (Sc::of(h, self.alpha, 0, ty::I32), Sc::of(h, self.beta, 0, ty::I32)) };
        let (a, b) = (operand(self.a, self.lda, self.sa, ty::I8), operand(self.b, self.ldb, self.sb, ty::I8));
        let d = operand(self.d.cast_const(), self.ldd, self.sd, ty::I32);
        let (m, n, k) = (self.m, self.n, self.k);
        generic::gemm_kernel(
            h,
            ty::D,
            op(self.ta),
            op(self.tb),
            m,
            n,
            k,
            alpha,
            a,
            S::GENERAL,
            b,
            S::GENERAL,
            beta,
            d,
            0,
            0,
            self.batch,
        )
    }
}

/// cuBLAS's algorithm for rocBLAS's `algo` and `solution_index`: `Err(rocblas_status_invalid_value)` for an index
/// that names no solution.
pub fn algorithm(algo: rocblas_gemm_algo, solution_index: i32) -> Result<i32, rocblas_status> {
    if algo != rocblas_gemm_algo_solution_index || solution_index <= 0 {
        return Ok(cublas::algo::DEFAULT);
    }
    if solution_index > SOLUTIONS {
        return Err(rocblas_status_invalid_value);
    }
    Ok(cublas::algo::ALGO0 + solution_index - 1)
}

/// What AMD's library does for a GEMM call (`real`): runs it (`ZLOCM_TENSILE=1`), answers the fitness query, or
/// checks the solution index named.
pub enum Amd {
    Run,
    Check,
}

/// The library and what it does for a call of `algo`, `solution_index` and `flags` on `handle`: `None` when zlocm
/// alone answers (no index named, or no AMD library for the architecture).
///
/// # Safety
/// `handle` is zlocm's handle, or invalid.
pub unsafe fn amd_role(
    handle: rocblas_handle,
    algo: rocblas_gemm_algo,
    solution_index: i32,
    flags: u32,
) -> Result<Option<(&'static crate::real::Lib, Amd)>, rocblas_status> {
    if let Some(l) = crate::real::exact() {
        return Ok(Some((l, Amd::Run)));
    }
    // SAFETY: as the caller promises.
    let fitness = unsafe { Handle::peek(handle) }.is_ok_and(|h| !h.fitness.is_null());
    // rocBLAS's default solution: c_rocblas_default_solution (0) or -1.
    let named = algo == rocblas_gemm_algo_solution_index && solution_index != 0 && solution_index != -1;
    let check = flags & rocblas_gemm_flags_check_solution_index != 0;
    if !fitness && !named && !check {
        return Ok(None);
    }
    match crate::real::amd()? {
        None => Ok(None),
        Some(l) if fitness => Ok(Some((l, Amd::Run))),
        Some(l) => Ok(Some((l, Amd::Check))),
    }
}

/// AMD's part of a GEMM call (`amd_role`), with the call's own arguments: its status when that is the call's
/// (the real library ran it or answered the fitness query; the index named no solution; only the check was asked),
/// else on to zlocm's product with the default solution.
macro_rules! amd_part {
    ($handle:ident, $algo:ident, $index:ident, $flags:ident, $g:ident, $name:ident($($arg:ident: $ty:ty),* $(,)?)) => {
        // SAFETY: the caller's handle.
        match unsafe { amd_role($handle, $algo, $index, $flags) } {
            Err(s) => return s,
            Ok(None) => {}
            Ok(Some((l, Amd::Run))) => return crate::real::real_call!(l, $name($handle $(, $arg: $ty)*)),
            Ok(Some((l, Amd::Check))) => {
                let only = $flags & rocblas_gemm_flags_check_solution_index != 0;
                let $flags = $flags | rocblas_gemm_flags_check_solution_index;
                let s = crate::real::real_call!(l, $name($handle $(, $arg: $ty)*));
                if s != rocblas_status_success || only {
                    return s;
                }
                // SAFETY: the caller's arguments.
                return unsafe {
                    gemm($handle, $g, rocblas_gemm_algo_standard, 0, $flags & !rocblas_gemm_flags_check_solution_index)
                };
            }
        }
    };
}

/// Runs `g` on the handle: checks, the solution (only checked with `rocblas_gemm_flags_check_solution_index`), the
/// product.
unsafe fn gemm(
    handle: rocblas_handle,
    g: Gemm,
    algo: rocblas_gemm_algo,
    solution_index: i32,
    flags: u32,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if let Err(s) = g.check(h, false) {
                return s;
            }
            if g.compute_type().is_none() {
                return rocblas_status_not_implemented;
            }
            let algo = or_return!(algorithm(algo, solution_index));
            if flags & rocblas_gemm_flags_check_solution_index != 0 {
                return rocblas_status_success;
            }
            // Half sums, as Tensile's gfx950 HB kernels.
            if crate::epilogue::half_sums(&g) {
                return h.timed(|h| crate::epilogue::hb(&g, h));
            }
            let tensile = crate::epilogue::takes(&g);
            // Single-precision copies of half scalars on the device (see `Gemm::run`).
            let scalars = if !tensile && g.compute_type() == Some(compute::C16F) && h.pointer_mode != 0 {
                let m = h.malloc(&[8]);
                if !m.success {
                    return rocblas_status_memory_error;
                }
                Some(m)
            } else {
                None
            };
            let p = scalars.as_ref().map_or(0, |m| m.pointers[0]);
            // Half and bfloat16 products: Tensile's epilogue over cuBLAS's sums in the handle's memory, else (a
            // capture before the handle's memory is allocated, a workspace too small) on zlocm's tensor-core kernel.
            let epi = tensile
                .then(|| crate::epilogue::workspace(&g))
                .flatten()
                .map(|n| (h.malloc(&[n]), n))
                .filter(|(m, _)| m.success && (m.of_handle() || h.stream_order));
            h.timed(|h| match &epi {
                Some((m, n)) => crate::epilogue::run(&g, h, algo, m.pointers[0], *n),
                // No memory of the handle's to lend: the whole product on zlocm's kernel, the epilogue in registers.
                None if tensile => crate::epilogue::direct(&g, h),
                None => g.run(h, algo, p),
            })
        })
    }
}

/// Lists the solutions of `g` as rocBLAS's `getAllSolutions`.
unsafe fn solutions(handle: rocblas_handle, g: Gemm, list_array: *mut i32, list_size: *mut i32) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if let Err(s) = g.check(h, true) {
                return s;
            }
            if g.compute_type().is_none() {
                return rocblas_status_not_implemented;
            }
            list(list_array, list_size)
        })
    }
}

/// Writes the solution list (`*list_size` of them into `list_array`, padded with 0), or its length when `list_array`
/// is null.
unsafe fn list(list_array: *mut i32, list_size: *mut i32) -> rocblas_status {
    if list_size.is_null() {
        return rocblas_status_invalid_pointer;
    }
    // SAFETY: the caller's list and its size.
    unsafe {
        if list_array.is_null() {
            *list_size = SOLUTIONS;
            return rocblas_status_success;
        }
        for i in 0..(*list_size).max(0) {
            *list_array.add(i as usize) = if i < SOLUTIONS { i + 1 } else { 0 };
        }
    }
    rocblas_status_success
}

/// The `get_solutions_by_type` problem: a 4 x 4 x 4 product of the types.
fn by_type(input: rocblas_datatype, output: rocblas_datatype, compute: rocblas_datatype, batched: bool) -> Gemm {
    let dummy: *const c_void = std::ptr::NonNull::<u64>::dangling().as_ptr().cast_const().cast();
    Gemm {
        ta: rocblas_operation_none,
        tb: rocblas_operation_none,
        m: 4,
        n: 4,
        k: 4,
        alpha: dummy,
        a: dummy,
        a_type: input,
        lda: 4,
        sa: 16,
        b: dummy,
        b_type: input,
        ldb: 4,
        sb: 16,
        beta: dummy,
        c: dummy,
        c_type: output,
        ldc: 4,
        sc: 16,
        d: dummy.cast_mut(),
        d_type: output,
        ldd: 4,
        sd: 16,
        batch: 1,
        compute,
        arrays: batched,
    }
}

/// A `Gemm` from rocBLAS's argument list (`$sa`... the strides, 0 when unbatched or batched by arrays).
macro_rules! gemm_of {
    ($ta:expr, $tb:expr, $m:expr, $n:expr, $k:expr, $alpha:expr, $a:expr, $at:expr, $lda:expr, $sa:expr, $b:expr,
     $bt:expr, $ldb:expr, $sb:expr, $beta:expr, $c:expr, $ct:expr, $ldc:expr, $sc:expr, $d:expr, $dt:expr,
     $ldd:expr, $sd:expr, $batch:expr, $compute:expr, $arrays:expr) => {
        Gemm {
            ta: $ta,
            tb: $tb,
            m: $m as i64,
            n: $n as i64,
            k: $k as i64,
            alpha: $alpha,
            a: $a,
            a_type: $at,
            lda: $lda as i64,
            sa: $sa,
            b: $b,
            b_type: $bt,
            ldb: $ldb as i64,
            sb: $sb,
            beta: $beta,
            c: $c,
            c_type: $ct,
            ldc: $ldc as i64,
            sc: $sc,
            d: $d,
            d_type: $dt,
            ldd: $ldd as i64,
            sd: $sd,
            batch: $batch as i64,
            compute: $compute,
            arrays: $arrays,
        }
    };
}

/// `rocblas_gemm_ex` and `rocblas_gemm_ex_64`.
macro_rules! gemm_ex {
    ($($name:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const c_void, a: *const c_void, a_type: rocblas_datatype, lda: $int, b: *const c_void,
            b_type: rocblas_datatype, ldb: $int, beta: *const c_void, c: *const c_void, c_type: rocblas_datatype,
            ldc: $int, d: *mut c_void, d_type: rocblas_datatype, ldd: $int, compute_type: rocblas_datatype,
            algo: rocblas_gemm_algo, solution_index: i32, flags: u32,
        ) -> rocblas_status {
            let g = gemm_of!(transA, transB, m, n, k, alpha, a, a_type, lda, 0, b, b_type, ldb, 0, beta, c, c_type,
                ldc, 0, d, d_type, ldd, 0, 1, compute_type, false);
            amd_part!(handle, algo, solution_index, flags, g, $name(transA: rocblas_operation,
                transB: rocblas_operation, m: $int, n: $int, k: $int, alpha: *const c_void, a: *const c_void,
                a_type: rocblas_datatype, lda: $int, b: *const c_void, b_type: rocblas_datatype, ldb: $int,
                beta: *const c_void, c: *const c_void, c_type: rocblas_datatype, ldc: $int, d: *mut c_void,
                d_type: rocblas_datatype, ldd: $int, compute_type: rocblas_datatype, algo: rocblas_gemm_algo,
                solution_index: i32, flags: u32));
            // SAFETY: the caller's arguments.
            unsafe { gemm(handle, g, algo, solution_index, flags) }
        }
    )*};
}

/// `rocblas_gemm_batched_ex` and its `_64`.
macro_rules! gemm_batched_ex {
    ($($name:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const c_void, a: *const c_void, a_type: rocblas_datatype, lda: $int, b: *const c_void,
            b_type: rocblas_datatype, ldb: $int, beta: *const c_void, c: *const c_void, c_type: rocblas_datatype,
            ldc: $int, d: *mut c_void, d_type: rocblas_datatype, ldd: $int, batch_count: $int,
            compute_type: rocblas_datatype, algo: rocblas_gemm_algo, solution_index: i32, flags: u32,
        ) -> rocblas_status {
            let g = gemm_of!(transA, transB, m, n, k, alpha, a, a_type, lda, 0, b, b_type, ldb, 0, beta, c, c_type,
                ldc, 0, d, d_type, ldd, 0, batch_count, compute_type, true);
            amd_part!(handle, algo, solution_index, flags, g, $name(transA: rocblas_operation,
                transB: rocblas_operation, m: $int, n: $int, k: $int, alpha: *const c_void, a: *const c_void,
                a_type: rocblas_datatype, lda: $int, b: *const c_void, b_type: rocblas_datatype, ldb: $int,
                beta: *const c_void, c: *const c_void, c_type: rocblas_datatype, ldc: $int, d: *mut c_void,
                d_type: rocblas_datatype, ldd: $int, batch_count: $int, compute_type: rocblas_datatype,
                algo: rocblas_gemm_algo, solution_index: i32, flags: u32));
            // SAFETY: the caller's arguments.
            unsafe { gemm(handle, g, algo, solution_index, flags) }
        }
    )*};
}

/// `rocblas_gemm_strided_batched_ex` and its `_64`.
macro_rules! gemm_strided_batched_ex {
    ($($name:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const c_void, a: *const c_void, a_type: rocblas_datatype, lda: $int, stride_a: rocblas_stride,
            b: *const c_void, b_type: rocblas_datatype, ldb: $int, stride_b: rocblas_stride, beta: *const c_void,
            c: *const c_void, c_type: rocblas_datatype, ldc: $int, stride_c: rocblas_stride, d: *mut c_void,
            d_type: rocblas_datatype, ldd: $int, stride_d: rocblas_stride, batch_count: $int,
            compute_type: rocblas_datatype, algo: rocblas_gemm_algo, solution_index: i32, flags: u32,
        ) -> rocblas_status {
            let g = gemm_of!(transA, transB, m, n, k, alpha, a, a_type, lda, stride_a, b, b_type, ldb, stride_b,
                beta, c, c_type, ldc, stride_c, d, d_type, ldd, stride_d, batch_count, compute_type, false);
            amd_part!(handle, algo, solution_index, flags, g, $name(transA: rocblas_operation,
                transB: rocblas_operation, m: $int, n: $int, k: $int, alpha: *const c_void, a: *const c_void,
                a_type: rocblas_datatype, lda: $int, stride_a: rocblas_stride, b: *const c_void,
                b_type: rocblas_datatype, ldb: $int, stride_b: rocblas_stride, beta: *const c_void,
                c: *const c_void, c_type: rocblas_datatype, ldc: $int, stride_c: rocblas_stride, d: *mut c_void,
                d_type: rocblas_datatype, ldd: $int, stride_d: rocblas_stride, batch_count: $int,
                compute_type: rocblas_datatype, algo: rocblas_gemm_algo, solution_index: i32, flags: u32));
            // SAFETY: the caller's arguments.
            unsafe { gemm(handle, g, algo, solution_index, flags) }
        }
    )*};
}

gemm_ex! {
    rocblas_gemm_ex: rocblas_int;
    rocblas_gemm_ex_64: i64;
}
gemm_batched_ex! {
    rocblas_gemm_batched_ex: rocblas_int;
    rocblas_gemm_batched_ex_64: i64;
}
gemm_strided_batched_ex! {
    rocblas_gemm_strided_batched_ex: rocblas_int;
    rocblas_gemm_strided_batched_ex_64: i64;
}

pub unsafe fn rocblas_gemm_ex_get_solutions(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    b: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    beta: *const c_void,
    c: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    d: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    compute_type: rocblas_datatype,
    algo: rocblas_gemm_algo,
    flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // AMD's solutions on gfx950.
    match crate::real::amd() {
        Err(s) => return s,
        Ok(Some(l)) => {
            return crate::real::real_call!(
                l,
                rocblas_gemm_ex_get_solutions(
                    handle,
                    transA: rocblas_operation,
                    transB: rocblas_operation,
                    m: rocblas_int,
                    n: rocblas_int,
                    k: rocblas_int,
                    alpha: *const c_void,
                    a: *const c_void,
                    a_type: rocblas_datatype,
                    lda: rocblas_int,
                    b: *const c_void,
                    b_type: rocblas_datatype,
                    ldb: rocblas_int,
                    beta: *const c_void,
                    c: *const c_void,
                    c_type: rocblas_datatype,
                    ldc: rocblas_int,
                    d: *mut c_void,
                    d_type: rocblas_datatype,
                    ldd: rocblas_int,
                    compute_type: rocblas_datatype,
                    algo: rocblas_gemm_algo,
                    flags: u32,
                    list_array: *mut rocblas_int,
                    list_size: *mut rocblas_int,
                )
            );
        }
        Ok(None) => {}
    }
    let g = gemm_of!(
        transA,
        transB,
        m,
        n,
        k,
        alpha,
        a,
        a_type,
        lda,
        0,
        b,
        b_type,
        ldb,
        0,
        beta,
        c,
        c_type,
        ldc,
        0,
        d,
        d_type,
        ldd,
        0,
        1,
        compute_type,
        false
    );
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, g, list_array, list_size) }
}

pub unsafe fn rocblas_gemm_batched_ex_get_solutions(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    b: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    beta: *const c_void,
    c: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    d: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    batch_count: rocblas_int,
    compute_type: rocblas_datatype,
    algo: rocblas_gemm_algo,
    flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // AMD's solutions on gfx950.
    match crate::real::amd() {
        Err(s) => return s,
        Ok(Some(l)) => {
            return crate::real::real_call!(
                l,
                rocblas_gemm_batched_ex_get_solutions(
                    handle,
                    transA: rocblas_operation,
                    transB: rocblas_operation,
                    m: rocblas_int,
                    n: rocblas_int,
                    k: rocblas_int,
                    alpha: *const c_void,
                    a: *const c_void,
                    a_type: rocblas_datatype,
                    lda: rocblas_int,
                    b: *const c_void,
                    b_type: rocblas_datatype,
                    ldb: rocblas_int,
                    beta: *const c_void,
                    c: *const c_void,
                    c_type: rocblas_datatype,
                    ldc: rocblas_int,
                    d: *mut c_void,
                    d_type: rocblas_datatype,
                    ldd: rocblas_int,
                    batch_count: rocblas_int,
                    compute_type: rocblas_datatype,
                    algo: rocblas_gemm_algo,
                    flags: u32,
                    list_array: *mut rocblas_int,
                    list_size: *mut rocblas_int,
                )
            );
        }
        Ok(None) => {}
    }
    let g = gemm_of!(
        transA,
        transB,
        m,
        n,
        k,
        alpha,
        a,
        a_type,
        lda,
        0,
        b,
        b_type,
        ldb,
        0,
        beta,
        c,
        c_type,
        ldc,
        0,
        d,
        d_type,
        ldd,
        0,
        batch_count,
        compute_type,
        true
    );
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, g, list_array, list_size) }
}

pub unsafe fn rocblas_gemm_strided_batched_ex_get_solutions(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    stride_a: rocblas_stride,
    b: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    stride_b: rocblas_stride,
    beta: *const c_void,
    c: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    stride_c: rocblas_stride,
    d: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    stride_d: rocblas_stride,
    batch_count: rocblas_int,
    compute_type: rocblas_datatype,
    algo: rocblas_gemm_algo,
    flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // AMD's solutions on gfx950.
    match crate::real::amd() {
        Err(s) => return s,
        Ok(Some(l)) => {
            return crate::real::real_call!(
                l,
                rocblas_gemm_strided_batched_ex_get_solutions(
                    handle,
                    transA: rocblas_operation,
                    transB: rocblas_operation,
                    m: rocblas_int,
                    n: rocblas_int,
                    k: rocblas_int,
                    alpha: *const c_void,
                    a: *const c_void,
                    a_type: rocblas_datatype,
                    lda: rocblas_int,
                    stride_a: rocblas_stride,
                    b: *const c_void,
                    b_type: rocblas_datatype,
                    ldb: rocblas_int,
                    stride_b: rocblas_stride,
                    beta: *const c_void,
                    c: *const c_void,
                    c_type: rocblas_datatype,
                    ldc: rocblas_int,
                    stride_c: rocblas_stride,
                    d: *mut c_void,
                    d_type: rocblas_datatype,
                    ldd: rocblas_int,
                    stride_d: rocblas_stride,
                    batch_count: rocblas_int,
                    compute_type: rocblas_datatype,
                    algo: rocblas_gemm_algo,
                    flags: u32,
                    list_array: *mut rocblas_int,
                    list_size: *mut rocblas_int,
                )
            );
        }
        Ok(None) => {}
    }
    let g = gemm_of!(
        transA,
        transB,
        m,
        n,
        k,
        alpha,
        a,
        a_type,
        lda,
        stride_a,
        b,
        b_type,
        ldb,
        stride_b,
        beta,
        c,
        c_type,
        ldc,
        stride_c,
        d,
        d_type,
        ldd,
        stride_d,
        batch_count,
        compute_type,
        false
    );
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, g, list_array, list_size) }
}

pub unsafe fn rocblas_gemm_ex_get_solutions_by_type(
    handle: rocblas_handle,
    input_type: rocblas_datatype,
    output_type: rocblas_datatype,
    compute_type: rocblas_datatype,
    flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // AMD's solutions on gfx950.
    match crate::real::amd() {
        Err(s) => return s,
        Ok(Some(l)) => {
            return crate::real::real_call!(
                l,
                rocblas_gemm_ex_get_solutions_by_type(
                    handle,
                    input_type: rocblas_datatype,
                    output_type: rocblas_datatype,
                    compute_type: rocblas_datatype,
                    flags: u32,
                    list_array: *mut rocblas_int,
                    list_size: *mut rocblas_int,
                )
            );
        }
        Ok(None) => {}
    }
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, by_type(input_type, output_type, compute_type, false), list_array, list_size) }
}

pub unsafe fn rocblas_gemm_batched_ex_get_solutions_by_type(
    handle: rocblas_handle,
    input_type: rocblas_datatype,
    output_type: rocblas_datatype,
    compute_type: rocblas_datatype,
    flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // AMD's solutions on gfx950.
    match crate::real::amd() {
        Err(s) => return s,
        Ok(Some(l)) => {
            return crate::real::real_call!(
                l,
                rocblas_gemm_batched_ex_get_solutions_by_type(
                    handle,
                    input_type: rocblas_datatype,
                    output_type: rocblas_datatype,
                    compute_type: rocblas_datatype,
                    flags: u32,
                    list_array: *mut rocblas_int,
                    list_size: *mut rocblas_int,
                )
            );
        }
        Ok(None) => {}
    }
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, by_type(input_type, output_type, compute_type, true), list_array, list_size) }
}

/// `rocblas_hgemm` and its batched, strided-batched and `_64` forms: gemm_ex's half product with a half compute
/// type, with half sums as rocBLAS's gfx950 kernels (`epilogue::hb`); C is D.
unsafe fn hgemm(
    handle: rocblas_handle,
    (ta, tb): (rocblas_operation, rocblas_operation),
    (m, n, k): (i64, i64, i64),
    alpha: *const rocblas_half,
    (a, lda, sa): (*const c_void, i64, i64),
    (b, ldb, sb): (*const c_void, i64, i64),
    beta: *const rocblas_half,
    (c, ldc, sc): (*mut c_void, i64, i64),
    batch: i64,
    arrays: bool,
) -> rocblas_status {
    let h = rocblas_datatype_f16_r;
    let g = gemm_of!(
        ta,
        tb,
        m,
        n,
        k,
        alpha.cast(),
        a,
        h,
        lda,
        sa,
        b,
        h,
        ldb,
        sb,
        beta.cast(),
        c.cast_const(),
        h,
        ldc,
        sc,
        c,
        h,
        ldc,
        sc,
        batch,
        h,
        arrays
    );
    // SAFETY: the caller's arguments.
    unsafe { gemm(handle, g, rocblas_gemm_algo_standard, 0, 0) }
}

macro_rules! hgemm_forms {
    ($($name:ident, $batched:ident, $strided:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const rocblas_half, A: *const rocblas_half, lda: $int, B: *const rocblas_half, ldb: $int,
            beta: *const rocblas_half, C: *mut rocblas_half, ldc: $int,
        ) -> rocblas_status {
            if let Some(l) = crate::real::exact() {
                return crate::real::real_call!(l, $name(handle, transA: rocblas_operation, transB: rocblas_operation,
                    m: $int, n: $int, k: $int, alpha: *const rocblas_half, A: *const rocblas_half, lda: $int,
                    B: *const rocblas_half, ldb: $int, beta: *const rocblas_half, C: *mut rocblas_half, ldc: $int));
            }
            let (m, n, k, lda, ldb, ldc) = (m as i64, n as i64, k as i64, lda as i64, ldb as i64, ldc as i64);
            // SAFETY: the caller's arguments.
            unsafe {
                hgemm(handle, (transA, transB), (m, n, k), alpha, (A.cast(), lda, 0), (B.cast(), ldb, 0), beta,
                    (C.cast(), ldc, 0), 1, false)
            }
        }

        pub unsafe fn $batched(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const rocblas_half, A: *const *const rocblas_half, lda: $int, B: *const *const rocblas_half,
            ldb: $int, beta: *const rocblas_half, C: *const *mut rocblas_half, ldc: $int, batch_count: $int,
        ) -> rocblas_status {
            if let Some(l) = crate::real::exact() {
                return crate::real::real_call!(l, $batched(handle, transA: rocblas_operation,
                    transB: rocblas_operation, m: $int, n: $int, k: $int, alpha: *const rocblas_half,
                    A: *const *const rocblas_half, lda: $int, B: *const *const rocblas_half, ldb: $int,
                    beta: *const rocblas_half, C: *const *mut rocblas_half, ldc: $int, batch_count: $int));
            }
            let (m, n, k, lda, ldb, ldc) = (m as i64, n as i64, k as i64, lda as i64, ldb as i64, ldc as i64);
            // SAFETY: the caller's arguments.
            unsafe {
                hgemm(handle, (transA, transB), (m, n, k), alpha, (A.cast(), lda, 0), (B.cast(), ldb, 0), beta,
                    (C.cast_mut().cast(), ldc, 0), batch_count as i64, true)
            }
        }

        pub unsafe fn $strided(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const rocblas_half, A: *const rocblas_half, lda: $int, stride_a: rocblas_stride,
            B: *const rocblas_half, ldb: $int, stride_b: rocblas_stride, beta: *const rocblas_half,
            C: *mut rocblas_half, ldc: $int, stride_c: rocblas_stride, batch_count: $int,
        ) -> rocblas_status {
            if let Some(l) = crate::real::exact() {
                return crate::real::real_call!(l, $strided(handle, transA: rocblas_operation,
                    transB: rocblas_operation, m: $int, n: $int, k: $int, alpha: *const rocblas_half,
                    A: *const rocblas_half, lda: $int, stride_a: rocblas_stride, B: *const rocblas_half, ldb: $int,
                    stride_b: rocblas_stride, beta: *const rocblas_half, C: *mut rocblas_half, ldc: $int,
                    stride_c: rocblas_stride, batch_count: $int));
            }
            let (m, n, k, lda, ldb, ldc) = (m as i64, n as i64, k as i64, lda as i64, ldb as i64, ldc as i64);
            // SAFETY: the caller's arguments.
            unsafe {
                hgemm(handle, (transA, transB), (m, n, k), alpha, (A.cast(), lda, stride_a), (B.cast(), ldb, stride_b),
                    beta, (C.cast(), ldc, stride_c), batch_count as i64, false)
            }
        }
    )*};
}

hgemm_forms! {
    rocblas_hgemm, rocblas_hgemm_batched, rocblas_hgemm_strided_batched: rocblas_int;
    rocblas_hgemm_64, rocblas_hgemm_batched_64, rocblas_hgemm_strided_batched_64: i64;
}
