//! rocBLAS's operations over operands as its internal templates take them (`kernels/blas.cu`): each operand a base
//! pointer or an array of pointers, with an element offset, an increment or leading dimension and a batch stride
//! ([`Op`]), each scalar a value or a device pointer with a batch stride ([`Sc`]), batched in one launch (a grid's z
//! dimension) as rocBLAS's kernels are. They serve rocBLAS's `rocblas_internal_*` templates (`internal`), its
//! strided-batched functions and its `_ex` level-1 functions.
//!
//! GEMMs of strided operands of one type (single, double and their complex types), whose scalars apply to every
//! batch, run on cuBLAS's strided-batched GEMM; the rest on zlocm's 64 x 64-tiled kernel, which also reads
//! symmetric, Hermitian and triangular operands and writes a triangle (symm, hemm, syrk, herk, syr2k, her2k, trmm).
//! trsm and trmm recurse as rocBLAS's (`rocblas_internal_trmm_recursive_template`): halves of the triangle, the
//! off-diagonal block a GEMM, blocks of order 32 a kernel.
#![allow(clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::cublas::{self, Cu};
use crate::handle::{Handle, cu_ok, cuda_status, driver};
use std::ffi::c_void;
use zlocm_kernels::{Kernels, Shape as Launch};
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/blas.fatbin")));

/// Element types of operands and scalars, as `blas.cuh`'s.
pub mod ty {
    pub const H: i32 = 0;
    pub const B: i32 = 1;
    pub const S: i32 = 2;
    pub const D: i32 = 3;
    pub const C: i32 = 4;
    pub const Z: i32 = 5;
    pub const I32: i32 = 6;
    pub const I64: i32 = 7;
    pub const I8: i32 = 8;
}

/// Bytes of an element of type `t`.
pub fn esize(t: i32) -> i64 {
    match t {
        ty::H | ty::B => 2,
        ty::S | ty::I32 => 4,
        ty::D | ty::C | ty::I64 => 8,
        ty::Z => 16,
        _ => 1,
    }
}

/// Whether `t` is a complex type.
pub fn complex(t: i32) -> bool {
    t == ty::C || t == ty::Z
}

/// The type of `rocblas_datatype` `t` (half, bfloat16, single, double, their complex types, int8, int32).
pub fn of_datatype(t: u32) -> Option<i32> {
    use zlocm_rocblas_sys::rocblas_datatype_::*;
    Some(match t {
        rocblas_datatype_f16_r => ty::H,
        rocblas_datatype_bf16_r => ty::B,
        rocblas_datatype_f32_r => ty::S,
        rocblas_datatype_f64_r => ty::D,
        rocblas_datatype_f32_c => ty::C,
        rocblas_datatype_f64_c => ty::Z,
        rocblas_datatype_i8_r => ty::I8,
        rocblas_datatype_i32_r => ty::I32,
        _ => return None,
    })
}

/// An operand: batch b's element `off` + i is at `p` + b * `stride` (strided), or of the array `p`'s pointer b
/// (`array`); `ld` is a vector's increment or a matrix's leading dimension; `ty` its element type.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub p: u64,
    pub off: i64,
    pub ld: i64,
    pub stride: i64,
    pub array: i32,
    pub ty: i32,
}

impl Op {
    /// A strided operand.
    pub fn strided(p: *const c_void, off: i64, ld: i64, stride: i64, ty: i32) -> Self {
        Self { p: p as u64, off, ld, stride, array: 0, ty }
    }

    /// An operand of an array of pointers.
    pub fn array(p: *const c_void, off: i64, ld: i64, ty: i32) -> Self {
        Self { p: p as u64, off, ld, stride: 0, array: 1, ty }
    }

    /// The matrix from element (i, j) on.
    pub fn at(self, i: i64, j: i64) -> Self {
        Self { off: self.off + i + j * self.ld, ..self }
    }

    /// The same memory read as type `ty`.
    pub fn of_type(self, ty: i32) -> Self {
        Self { ty, ..self }
    }
}

/// A scalar: batch b's is at `p` + b * `stride` (a device pointer), or the value `host` when `p` is null.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Sc {
    pub p: u64,
    pub stride: i64,
    pub ty: i32,
    pub pad: i32,
    pub host: [u64; 2],
}

impl Sc {
    /// The scalar `p` points at as the handle's pointer mode says: a device pointer (batch b's `stride` elements
    /// further), or a host one, read now (zero when null).
    ///
    /// # Safety
    /// In host pointer mode `p` is null or points at an element of type `ty`.
    pub unsafe fn of(h: &Handle, p: *const c_void, stride: i64, ty: i32) -> Self {
        // SAFETY: the caller's.
        unsafe { Self::at(h.pointer_mode != 0, p, stride, ty) }
    }

    /// The scalar `p` points at on the device (`device`) or the host, as [`Sc::of`].
    ///
    /// # Safety
    /// On the host `p` is null or points at an element of type `ty`.
    pub unsafe fn at(device: bool, p: *const c_void, stride: i64, ty: i32) -> Self {
        if device {
            return Self { p: p as u64, stride, ty, pad: 0, host: [0; 2] };
        }
        let mut host = [0u64; 2];
        if !p.is_null() {
            // SAFETY: the caller's; at most 16 bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(p.cast::<u8>(), host.as_mut_ptr().cast::<u8>(), esize(ty) as usize)
            };
        }
        Self { p: 0, stride: 0, ty, pad: 0, host }
    }

    /// The real value `v` as a scalar of type `ty` (single, double, or their complex types: the real part).
    pub fn value(v: f64, ty: i32) -> Self {
        let host = match ty {
            ty::S | ty::C => [u64::from((v as f32).to_bits()), 0],
            ty::H => [u64::from(f16_bits(v as f32)), 0],
            _ => [v.to_bits(), 0],
        };
        Self { p: 0, stride: 0, ty, pad: 0, host }
    }

    /// Whether it is a value (not a device pointer).
    pub fn is_value(&self) -> bool {
        self.p == 0
    }

    /// Whether it is the value zero.
    pub fn is_zero(&self) -> bool {
        self.p == 0 && self.host.iter().all(|&w| w & !SIGN_BITS[self.ty as usize % SIGN_BITS.len()] == 0)
    }

    /// Whether it is the value one.
    pub fn is_one(&self) -> bool {
        self.p == 0
            && match self.ty {
                ty::H => self.host[0] as u16 == 0x3c00,
                ty::S | ty::C => self.host[0] as u32 == 1f32.to_bits() && (self.host[0] >> 32) == 0,
                _ => self.host[0] == 1f64.to_bits() && (self.ty != ty::Z || self.host[1] == 0),
            }
    }
}

/// The sign bits of a value's words by type (so that -0 is zero).
const SIGN_BITS: [u64; 9] = [0x8000, 0x8000, 0x8000_0000, 1 << 63, 0x8000_0000_8000_0000, 1 << 63, 0, 0, 0];

/// The bits of the half nearest `v`.
fn f16_bits(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    if exp >= 31 {
        return sign | 0x7c00 | u16::from(v.is_nan()) << 9;
    }
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = man | 0x80_0000;
        let shift = (14 - exp) as u32;
        let half = 1 << (shift - 1);
        let r = m >> shift;
        let rem = m & ((1 << shift) - 1);
        let r = if rem > half || (rem == half && r & 1 == 1) { r + 1 } else { r };
        return sign | r as u16;
    }
    let r = (exp as u32) << 10 | man >> 13;
    let rem = man & 0x1fff;
    let r = if rem > 0x1000 || (rem == 0x1000 && r & 1 == 1) { r + 1 } else { r };
    sign | r as u16
}

/// How the GEMM kernel reads an operand (`blas.cu`'s Shape).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub mode: i32,
    pub upper: i32,
    pub unit: i32,
    pub pad: i32,
}

impl Shape {
    pub const GENERAL: Self = Self { mode: 0, upper: 0, unit: 0, pad: 0 };
    pub fn symmetric(upper: bool, herm: bool) -> Self {
        Self { mode: if herm { 2 } else { 1 }, upper: upper.into(), unit: 0, pad: 0 }
    }
    pub fn triangular(upper: bool, unit: bool) -> Self {
        Self { mode: 3, upper: upper.into(), unit: unit.into(), pad: 0 }
    }
}

/// The suffix of the kernels computing in type `t`: h, s, d, c, z.
pub fn suffix(t: i32) -> &'static str {
    match t {
        ty::H => "h",
        ty::D => "d",
        ty::C => "c",
        ty::Z => "z",
        _ => "s",
    }
}

/// Launches `name` with `shape` on the handle's stream.
///
/// # Safety
/// `args` are the kernel's parameters, of its types, and what they refer to is valid for it.
pub unsafe fn launch(h: &Handle, name: &str, shape: Launch, args: &[*const c_void]) -> rocblas_status {
    // SAFETY: the caller's.
    match unsafe { KERNELS.launch(name, shape, h.stream, args) } {
        Ok(()) => rocblas_status_success,
        Err(500) => rocblas_status_not_implemented,
        Err(e) => cuda_status(e),
    }
}

/// The grid's z dimension for `batch` batches (the kernels loop over the rest).
fn batches(batch: i64) -> u32 {
    batch.clamp(1, 65535) as u32
}

/// `n` elements a batch, 256 threads a block, at most 65535 blocks (the kernels loop over the rest).
pub fn elementwise(n: i64, batch: i64) -> Launch {
    let blocks = (n.max(1) as u64).div_ceil(256).min(65535) as u32;
    Launch { grid: (blocks, 1, batches(batch)), block: (256, 1, 1), shared: 0 }
}

macro_rules! args {
    ($($a:expr),* $(,)?) => { [$((&raw const $a).cast::<c_void>()),*] };
}

/// Quick return of the operations: nothing to do.
fn empty(n: i64, batch: i64) -> bool {
    n <= 0 || batch <= 0
}

// ---- level 1 ----

/// y = alpha x + y in `ex`.
pub fn axpy(h: &Handle, ex: i32, n: i64, alpha: Sc, x: Op, y: Op, batch: i64) -> rocblas_status {
    if empty(n, batch) || alpha.is_zero() {
        return rocblas_status_success;
    }
    let name = format!("zl_axpy_{}", suffix(ex));
    // SAFETY: zl_axpy's parameters.
    unsafe { launch(h, &name, elementwise(n, batch), &args![n, alpha, x, y, batch]) }
}

/// x = alpha x in `ex`.
pub fn scal(h: &Handle, ex: i32, n: i64, alpha: Sc, x: Op, batch: i64) -> rocblas_status {
    if empty(n, batch) || x.ld <= 0 {
        return rocblas_status_success;
    }
    let name = format!("zl_scal_{}", suffix(ex));
    // SAFETY: zl_scal's parameters.
    unsafe { launch(h, &name, elementwise(n, batch), &args![n, alpha, x, batch]) }
}

/// y = x, or x and y exchanged (`swap`).
pub fn copy(h: &Handle, n: i64, x: Op, y: Op, swap: bool, batch: i64) -> rocblas_status {
    if empty(n, batch) {
        return rocblas_status_success;
    }
    let swap = i32::from(swap);
    // SAFETY: zl_copy's parameters.
    unsafe { launch(h, "zl_copy", elementwise(n, batch), &args![n, x, y, swap, batch]) }
}

/// x = c x + s y, y = c y - conj(s) x in `ex`.
pub fn rot(h: &Handle, ex: i32, n: i64, x: Op, y: Op, c: Sc, s: Sc, batch: i64) -> rocblas_status {
    if empty(n, batch) {
        return rocblas_status_success;
    }
    let name = format!("zl_rot_{}", suffix(ex));
    // SAFETY: zl_rot's parameters.
    unsafe { launch(h, &name, elementwise(n, batch), &args![n, x, y, c, s, batch]) }
}

/// The modified Givens rotation of x and y by param (its five values on the device; a null `param.p` takes `host`'s
/// for every batch).
pub fn rotm(h: &Handle, n: i64, x: Op, y: Op, param: Op, host: [f64; 5], batch: i64) -> rocblas_status {
    if empty(n, batch) {
        return rocblas_status_success;
    }
    let name = format!("zl_rotm_{}", suffix(x.ty));
    // SAFETY: zl_rotm's parameters (Param5 is five doubles).
    unsafe { launch(h, &name, elementwise(n, batch), &args![n, x, y, param, host, batch]) }
}

/// rotg of each batch's scalars (on the device).
pub fn rotg(h: &Handle, a: Op, b: Op, c: Op, s: Op, batch: i64) -> rocblas_status {
    if batch <= 0 {
        return rocblas_status_success;
    }
    let name = format!("zl_rotg_{}", suffix(a.ty));
    let shape = Launch { grid: ((batch as u64).div_ceil(32) as u32, 1, 1), block: (32, 1, 1), shared: 0 };
    // SAFETY: zl_rotg's parameters.
    unsafe { launch(h, &name, shape, &args![a, b, c, s, batch]) }
}

/// rotmg of each batch's scalars (on the device).
pub fn rotmg(h: &Handle, d1: Op, d2: Op, x1: Op, y1: Op, param: Op, batch: i64) -> rocblas_status {
    if batch <= 0 {
        return rocblas_status_success;
    }
    let name = format!("zl_rotmg_{}", suffix(d1.ty));
    let shape = Launch { grid: ((batch as u64).div_ceil(32) as u32, 1, 1), block: (32, 1, 1), shared: 0 };
    // SAFETY: zl_rotmg's parameters.
    unsafe { launch(h, &name, shape, &args![d1, d2, x1, y1, param, batch]) }
}

/// What a reduction computes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reduce {
    /// x . y (x conjugated with `true`).
    Dot(bool),
    /// The square root of the sum of |x_i|^2.
    Nrm2,
    /// The sum of |re x_i| + |im x_i|.
    Asum,
}

/// Blocks of partial results a batch of a reduction of `n` elements: 1024 threads a block, each summing at least 4
/// elements, so that they fit rocBLAS's workspace (`rocblas_reduction_workspace_size`: a block per 512 x 8 elements
/// at most, and one more, a batch).
pub fn reduction_blocks(n: i64) -> i64 {
    (n.max(1) - 1) / (512 * 8) + 1
}

/// Bytes of workspace a reduction of `n` elements in `ex` takes for `batch` batches: [`reduction_blocks`] partial
/// results and one result a batch.
pub fn reduction_workspace(n: i64, ex: i32, batch: i64) -> usize {
    ((reduction_blocks(n) + 1) * batch.max(1) * esize(ex)) as usize
}

/// result (batch b's at element b * result.ld) = the reduction of x (and y) in `ex`, partial results in `work`
/// ([`reduction_workspace`] bytes, on the device). A result on the host (`host`, of `result.ty`) is written
/// through workspace, the stream waited for (as rocBLAS's).
///
/// # Safety
/// `work` holds the bytes; with `host`, `result.p` points at `batch` elements on the host.
pub unsafe fn reduce(
    h: &Handle,
    ex: i32,
    what: Reduce,
    n: i64,
    x: Op,
    y: Op,
    batch: i64,
    result: Op,
    host: bool,
    work: u64,
) -> rocblas_status {
    if batch <= 0 {
        return rocblas_status_success;
    }
    let blocks = reduction_blocks(n);
    let out =
        if host { Op::strided((work + (blocks * batch * esize(ex)) as u64) as _, 0, 1, 0, result.ty) } else { result };
    let s = suffix(ex);
    let (conj, kind, sqrt) = match what {
        Reduce::Dot(c) => (i32::from(c), 0, 0),
        Reduce::Nrm2 => (0, 1, 1),
        Reduce::Asum => (0, 2, 0),
    };
    let n = n.max(0);
    let partial = Launch { grid: (blocks as u32, 1, batches(batch)), block: (1024, 1, 1), shared: 0 };
    let final_ = Launch { grid: (1, 1, batches(batch)), block: (1024, 1, 1), shared: 0 };
    // SAFETY: the kernels' parameters; the workspace holds the partials.
    let st = unsafe {
        let st = launch(h, &format!("zl_dot_partial_{s}"), partial, &args![n, x, y, conj, kind, work, batch]);
        if st != rocblas_status_success {
            return st;
        }
        launch(h, &format!("zl_dot_final_{s}"), final_, &args![work, blocks, sqrt, out, batch])
    };
    if st != rocblas_status_success || !host {
        return st;
    }
    // SAFETY: the caller's host results.
    unsafe { to_host(h, result.p, out.p, (batch * esize(result.ty)) as usize) }
}

/// Copies `bytes` bytes of the device's `src` to the host's `dst` on the handle's stream and waits for them, as
/// rocBLAS returns host results; `rocblas_status_internal_error` in a capture of the stream (rocBLAS's
/// hipStreamSynchronize is refused there).
///
/// # Safety
/// `dst` holds the bytes.
pub unsafe fn to_host(h: &Handle, dst: u64, src: u64, bytes: usize) -> rocblas_status {
    if h.capturing() != Ok(false) {
        return rocblas_status_internal_error;
    }
    let d = match driver() {
        Ok(d) => d,
        Err(s) => return s,
    };
    // SAFETY: the caller's.
    let r = unsafe {
        cu_ok((d.cuMemcpyAsync)(dst, src, bytes, h.stream)).and_then(|()| cu_ok((d.cuStreamSynchronize)(h.stream)))
    };
    r.err().unwrap_or(rocblas_status_success)
}

/// iamax (or iamin: `min`) of x into `result` (int32 or int64 elements, batch b's at b * result.ld), as
/// [`reduce`]: partials in `work` (at least [`amax_workspace`] bytes), laid out as rocBLAS's
/// `rocblas_index_value_t` (or `rocblas_index_64_value_t`: `wide`).
///
/// # Safety
/// As [`reduce`].
pub unsafe fn amax(
    h: &Handle,
    min: bool,
    wide: bool,
    n: i64,
    x: Op,
    batch: i64,
    result: Op,
    host: bool,
    work: u64,
) -> rocblas_status {
    if batch <= 0 {
        return rocblas_status_success;
    }
    let blocks = reduction_blocks(n);
    let entry = amax_entry(x.ty, wide);
    let out =
        if host { Op::strided((work + (blocks * batch * entry) as u64) as _, 0, 1, 0, result.ty) } else { result };
    let (ex, real) = match x.ty {
        ty::D => ("d", "d"),
        ty::Z => ("z", "d"),
        ty::C => ("c", "s"),
        _ => ("s", "s"),
    };
    let (min, wide) = (i32::from(min), i32::from(wide));
    let n = n.max(0);
    let partial = Launch { grid: (blocks as u32, 1, batches(batch)), block: (1024, 1, 1), shared: 0 };
    let final_ = Launch { grid: (1, 1, batches(batch)), block: (1024, 1, 1), shared: 0 };
    // SAFETY: the kernels' parameters.
    let st = unsafe {
        let st = launch(h, &format!("zl_amax_partial_{ex}"), partial, &args![n, x, min, work, wide, batch]);
        if st != rocblas_status_success {
            return st;
        }
        launch(h, &format!("zl_amax_final_{real}"), final_, &args![work, wide, blocks, min, out, batch])
    };
    if st != rocblas_status_success || !host {
        return st;
    }
    // SAFETY: the caller's host results.
    unsafe { to_host(h, result.p, out.p, (batch * esize(result.ty)) as usize) }
}

/// Bytes of a partial result of iamax over elements of type `t`: rocBLAS's `rocblas_index_value_t` of the real
/// type (or `rocblas_index_64_value_t`: `wide`).
pub fn amax_entry(t: i32, wide: bool) -> i64 {
    if wide || matches!(t, ty::D | ty::Z) { 16 } else { 8 }
}

/// Bytes of workspace [`amax`] takes: rocBLAS's (`rocblas_reduction_workspace_size` with NB 1024) or less.
pub fn amax_workspace(n: i64, t: i32, wide: bool, batch: i64) -> usize {
    ((reduction_blocks(n) + 1) * batch.max(1) * amax_entry(t, wide)) as usize
}

// ---- level 2 ----

/// y = alpha op(A) x + beta y (op 0 none, 1 transpose, 2 conjugate transpose), A m x n, in `ex`.
pub fn gemv(
    h: &Handle,
    ex: i32,
    trans: i32,
    m: i64,
    n: i64,
    alpha: Sc,
    a: Op,
    x: Op,
    beta: Sc,
    y: Op,
    batch: i64,
) -> rocblas_status {
    let rows = if trans == 0 { m } else { n };
    if m <= 0 || n <= 0 || batch <= 0 || (alpha.is_zero() && beta.is_one()) {
        return rocblas_status_success;
    }
    let threads = if trans == 0 { rows } else { rows * 32 };
    let name = format!("zl_gemv_{}", suffix(ex));
    // SAFETY: zl_gemv's parameters.
    unsafe { launch(h, &name, elementwise(threads, batch), &args![trans, m, n, alpha, a, x, beta, y, batch]) }
}

/// A = alpha x y^T + A (y conjugated: `conj`), A m x n.
pub fn ger(
    h: &Handle,
    ex: i32,
    conj: bool,
    m: i64,
    n: i64,
    alpha: Sc,
    x: Op,
    y: Op,
    a: Op,
    batch: i64,
) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 || alpha.is_zero() {
        return rocblas_status_success;
    }
    let conj = i32::from(conj);
    let name = format!("zl_ger_{}", suffix(ex));
    // SAFETY: zl_ger's parameters.
    unsafe { launch(h, &name, elementwise(m * n, batch), &args![conj, m, n, alpha, x, y, a, batch]) }
}

/// y = alpha A x + beta y, A symmetric (Hermitian: `herm`) of its upper or lower triangle.
pub fn symv(
    h: &Handle,
    ex: i32,
    herm: bool,
    upper: bool,
    n: i64,
    alpha: Sc,
    a: Op,
    x: Op,
    beta: Sc,
    y: Op,
    batch: i64,
) -> rocblas_status {
    if n <= 0 || batch <= 0 || (alpha.is_zero() && beta.is_one()) {
        return rocblas_status_success;
    }
    let (herm, upper) = (i32::from(herm), i32::from(upper));
    let name = format!("zl_symv_{}", suffix(ex));
    // SAFETY: zl_symv's parameters.
    unsafe { launch(h, &name, elementwise(n, batch), &args![herm, upper, n, alpha, a, x, beta, y, batch]) }
}

/// A's triangle += alpha x y^T + alpha y x^T (`y`: syr2, her2) or alpha x x^T (syr, her), Hermitian with `herm`.
pub fn syr2(
    h: &Handle,
    ex: i32,
    herm: bool,
    upper: bool,
    n: i64,
    alpha: Sc,
    x: Op,
    y: Option<Op>,
    a: Op,
    batch: i64,
) -> rocblas_status {
    if n <= 0 || batch <= 0 || alpha.is_zero() {
        return rocblas_status_success;
    }
    let (herm, two, upper) = (i32::from(herm), i32::from(y.is_some()), i32::from(upper));
    let y = y.unwrap_or(x);
    let name = format!("zl_syr2_{}", suffix(ex));
    // SAFETY: zl_syr2's parameters.
    unsafe { launch(h, &name, elementwise(n * n, batch), &args![herm, two, upper, n, alpha, x, y, a, batch]) }
}

/// x = op(A) x, A triangular, through `w` (the device's workspace, `ws` elements of `ex` a batch apart, n each).
pub fn trmv(
    h: &Handle,
    ex: i32,
    upper: bool,
    trans: i32,
    unit: bool,
    n: i64,
    a: Op,
    x: Op,
    w: u64,
    ws: i64,
    batch: i64,
) -> rocblas_status {
    if n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let (upper, unit) = (i32::from(upper), i32::from(unit));
    let s = suffix(ex);
    // SAFETY: the kernels' parameters; w holds n elements a batch.
    unsafe {
        let st = launch(
            h,
            &format!("zl_trmv_{s}"),
            elementwise(n, batch),
            &args![upper, trans, unit, n, a, x, w, ws, batch],
        );
        if st != rocblas_status_success {
            return st;
        }
        launch(h, &format!("zl_trmv_copy_{s}"), elementwise(n, batch), &args![n, w, ws, x, batch])
    }
}

/// x = op(A)^-1 x, A triangular.
pub fn trsv(
    h: &Handle,
    ex: i32,
    upper: bool,
    trans: i32,
    unit: bool,
    n: i64,
    a: Op,
    x: Op,
    batch: i64,
) -> rocblas_status {
    if n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let (upper, unit) = (i32::from(upper), i32::from(unit));
    let shape = Launch { grid: (batch.min(65535) as u32, 1, 1), block: (256, 1, 1), shared: 0 };
    // SAFETY: zl_trsv's parameters.
    unsafe { launch(h, &format!("zl_trsv_{}", suffix(ex)), shape, &args![upper, trans, unit, n, a, x, batch]) }
}

// ---- level 3 ----

/// C (rows x cols: all, or its upper or lower triangle with `fill` 1 or 2) = alpha C; the identity with
/// `identity`.
pub fn set_matrix(
    h: &Handle,
    ex: i32,
    rows: i64,
    cols: i64,
    fill: i32,
    identity: bool,
    alpha: Sc,
    c: Op,
    batch: i64,
) -> rocblas_status {
    if rows <= 0 || cols <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let identity = i32::from(identity);
    // SAFETY: zl_set_matrix's parameters.
    unsafe {
        launch(
            h,
            &format!("zl_set_matrix_{}", suffix(ex)),
            elementwise(rows * cols, batch),
            &args![rows, cols, fill, identity, alpha, c, batch],
        )
    }
}

/// D = C (rows x cols), converted to D's type through `ex`.
pub fn copy_matrix(h: &Handle, ex: i32, rows: i64, cols: i64, c: Op, d: Op, batch: i64) -> rocblas_status {
    if rows <= 0 || cols <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    // SAFETY: zl_copy_matrix's parameters.
    unsafe {
        launch(
            h,
            &format!("zl_copy_matrix_{}", suffix(ex)),
            elementwise(rows * cols, batch),
            &args![rows, cols, c, d, batch],
        )
    }
}

/// The GEMM kernel's operation: C (its `fill`: 0 all, 1 upper, 2 lower) = alpha op(A) op(B) + beta C, A and B read
/// as their shapes say; `herm` bit 0 zeroes the diagonal's imaginary parts, bit 1 conjugates alpha.
pub fn gemm_kernel(
    h: &Handle,
    ex: i32,
    ta: i32,
    tb: i32,
    m: i64,
    n: i64,
    k: i64,
    alpha: Sc,
    a: Op,
    sa: Shape,
    b: Op,
    sb: Shape,
    beta: Sc,
    c: Op,
    fill: i32,
    herm: i32,
    batch: i64,
) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let k = k.max(0);
    let shape = Launch {
        grid: (
            (m as u64).div_ceil(64).min(u32::MAX as u64) as u32,
            (n as u64).div_ceil(64).min(65535) as u32,
            batches(batch),
        ),
        block: (256, 1, 1),
        shared: 0,
    };
    // SAFETY: zl_gemm's parameters.
    unsafe {
        launch(
            h,
            &format!("zl_gemm_{}", suffix(ex)),
            shape,
            &args![ta, tb, m, n, k, alpha, a, sa, b, sb, beta, c, fill, herm, batch],
        )
    }
}

/// C = alpha op(A) op(B) + beta C (op 0 none, 1 transpose, 2 conjugate transpose): cuBLAS's strided-batched GEMM
/// for strided operands of one type (single, double, complex) and scalars for every batch, else the kernel.
pub fn gemm(
    h: &Handle,
    ex: i32,
    ta: i32,
    tb: i32,
    m: i64,
    n: i64,
    k: i64,
    alpha: Sc,
    a: Op,
    b: Op,
    beta: Sc,
    c: Op,
    batch: i64,
) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 || (k <= 0 || alpha.is_zero()) && beta.is_one() {
        return rocblas_status_success;
    }
    let same = a.ty == ex && b.ty == ex && c.ty == ex && alpha.ty == ex && beta.ty == ex;
    let strided = a.array == 0 && b.array == 0 && c.array == 0;
    let scalars = (alpha.is_value() && beta.is_value())
        || (!alpha.is_value() && !beta.is_value() && alpha.stride == 0 && beta.stride == 0);
    let fits = [m, n, k, a.ld, b.ld, c.ld, batch].iter().all(|&v| v <= i64::from(i32::MAX));
    if same && strided && scalars && fits && k > 0 && ex != ty::H && ex != ty::B {
        let s = cublas_gemm(h, ex, ta, tb, m, n, k, alpha, a, b, beta, c, batch);
        if s != rocblas_status_not_implemented {
            return s;
        }
    }
    gemm_kernel(h, ex, ta, tb, m, n, k, alpha, a, Shape::GENERAL, b, Shape::GENERAL, beta, c, 0, 0, batch)
}

/// The address of element `off` of batch 0 of a strided operand.
fn addr(o: &Op) -> u64 {
    o.p.wrapping_add((o.off * esize(o.ty)) as u64)
}

/// cuBLAS's `cublas<t>gemmStridedBatched` on strided operands, its pointer mode the scalars' for the call.
fn cublas_gemm(
    h: &Handle,
    ex: i32,
    ta: i32,
    tb: i32,
    m: i64,
    n: i64,
    k: i64,
    alpha: Sc,
    a: Op,
    b: Op,
    beta: Sc,
    c: Op,
    batch: i64,
) -> rocblas_status {
    type F = unsafe extern "C" fn(
        Cu,
        i32,
        i32,
        i32,
        i32,
        i32,
        *const c_void,
        u64,
        i32,
        i64,
        u64,
        i32,
        i64,
        *const c_void,
        u64,
        i32,
        i64,
        i32,
    ) -> cublas::Status;
    static FNS: [std::sync::OnceLock<Option<F>>; 4] = [const { std::sync::OnceLock::new() }; 4];
    let (i, name): (usize, &[u8]) = match ex {
        ty::S => (0, b"cublasSgemmStridedBatched\0"),
        ty::D => (1, b"cublasDgemmStridedBatched\0"),
        ty::C => (2, b"cublasCgemmStridedBatched\0"),
        ty::Z => (3, b"cublasZgemmStridedBatched\0"),
        _ => return rocblas_status_not_implemented,
    };
    let Some(f) = cublas::function(&FNS[i], name) else { return rocblas_status_not_implemented };
    let device = !alpha.is_value();
    let (ap, bp) = if device {
        (alpha.p as *const c_void, beta.p as *const c_void)
    } else {
        (alpha.host.as_ptr().cast(), beta.host.as_ptr().cast())
    };
    let mode = |m: u32| cublas::cublas!(cublasSetPointerMode_v2(h.cublas, m) as fn(Cu, u32));
    let restore = h.pointer_mode != u32::from(device);
    if restore && mode(u32::from(device)) != rocblas_status_success {
        return rocblas_status_internal_error;
    }
    // SAFETY: strided operands of the type, as cuBLAS takes them.
    let s = cublas::status(unsafe {
        f(
            h.cublas,
            ta,
            tb,
            m as i32,
            n as i32,
            k as i32,
            ap,
            addr(&a),
            a.ld as i32,
            a.stride,
            addr(&b),
            b.ld as i32,
            b.stride,
            bp,
            addr(&c),
            c.ld as i32,
            c.stride,
            batch as i32,
        )
    });
    if restore {
        mode(h.pointer_mode);
    }
    s
}

/// The off-diagonal block of op(A) for a split of A's triangle of order `order` at `n1`: (the block's op, the
/// stored block) of the effective lower (T21) or upper (T12) triangle.
fn off_diagonal(a: Op, upper: bool, trans: i32, n1: i64) -> (i32, Op) {
    // A lower: T21 = A21 (at (n1, 0)); A upper: T12 = A12 (at (0, n1)); transposed, the other one.
    if upper { (trans, a.at(0, n1)) } else { (trans, a.at(n1, 0)) }
}

/// rocBLAS's split of a triangle's order for its recursion: a multiple of 32 near half.
fn split(order: i64) -> i64 {
    let half = order / 2;
    ((half + 31) / 32 * 32).min(order - 1).max(1)
}

/// B = alpha op(A)^-1 B (left) or alpha B op(A)^-1 (right), A triangular, B m x n.
pub fn trsm(
    h: &Handle,
    ex: i32,
    left: bool,
    upper: bool,
    trans: i32,
    unit: bool,
    m: i64,
    n: i64,
    alpha: Sc,
    a: Op,
    b: Op,
    batch: i64,
) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    tri(h, ex, true, left, upper, trans, unit, m, n, alpha, a, b, b, batch)
}

/// C = alpha op(A) B (left) or alpha B op(A) (right), A triangular, B and C m x n (C may be B).
pub fn trmm(
    h: &Handle,
    ex: i32,
    left: bool,
    upper: bool,
    trans: i32,
    unit: bool,
    m: i64,
    n: i64,
    alpha: Sc,
    a: Op,
    b: Op,
    c: Op,
    batch: i64,
) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    tri(h, ex, false, left, upper, trans, unit, m, n, alpha, a, b, c, batch)
}

/// trsm (`solve`, B into itself) or trmm (B into C), recursively.
fn tri(
    h: &Handle,
    ex: i32,
    solve: bool,
    left: bool,
    upper: bool,
    trans: i32,
    unit: bool,
    m: i64,
    n: i64,
    alpha: Sc,
    a: Op,
    b: Op,
    c: Op,
    batch: i64,
) -> rocblas_status {
    let order = if left { m } else { n };
    if order <= 32 {
        let vectors = if left { n } else { m };
        let (solve, left_, upper_, unit_) = (i32::from(solve), i32::from(left), i32::from(upper), i32::from(unit));
        let shape = Launch {
            grid: ((vectors as u64).div_ceil(32).min(65535) as u32, 1, batches(batch)),
            block: (32, 32, 1),
            shared: 0,
        };
        // SAFETY: zl_tri_small's parameters.
        return unsafe {
            launch(
                h,
                &format!("zl_tri_small_{}", suffix(ex)),
                shape,
                &args![solve, left_, upper_, trans, unit_, m, n, alpha, a, b, c, batch],
            )
        };
    }
    let n1 = split(order);
    let n2 = order - n1;
    let lower = upper == (trans != 0);
    let (a11, a22) = (a, a.at(n1, n1));
    let (op, off) = off_diagonal(a, upper, trans, n1);
    let one = Sc::value(1.0, ex);
    let minus_one = Sc::value(-1.0, ex);
    // The halves of B and C: rows (left) or columns (right), and their dimensions.
    let half = |o: Op, second: bool| match (second, left) {
        (false, _) => o,
        (true, true) => o.at(n1, 0),
        (true, false) => o.at(0, n1),
    };
    let dims = |k: i64| if left { (k, n) } else { (m, k) };
    let (b1, b2, c1, c2) = (half(b, false), half(b, true), half(c, false), half(c, true));
    let ((m1, w1), (m2, w2)) = (dims(n1), dims(n2));
    // The off-diagonal product into `dst` (dims of `dst_k`), from `src` (of order `src_k`).
    let update = |alpha: Sc, src: Op, src_k: i64, beta: Sc, dst: Op, dst_k: i64| {
        let (rows, cols) = dims(dst_k);
        if left {
            gemm(h, ex, op, 0, rows, cols, src_k, alpha, off, src, beta, dst, batch)
        } else {
            gemm(h, ex, 0, op, rows, cols, src_k, alpha, src, off, beta, dst, batch)
        }
    };
    macro_rules! go {
        ($e:expr) => {{
            let s = $e;
            if s != rocblas_status_success {
                return s;
            }
        }};
    }
    // Left lower and right upper: the first half stands alone (solve) or reads only itself (multiply).
    let first_alone = left == lower;
    if solve {
        if first_alone {
            go!(tri(h, ex, true, left, upper, trans, unit, m1, w1, alpha, a11, b1, b1, batch));
            go!(update(minus_one, b1, n1, alpha, b2, n2));
            tri(h, ex, true, left, upper, trans, unit, m2, w2, one, a22, b2, b2, batch)
        } else {
            go!(tri(h, ex, true, left, upper, trans, unit, m2, w2, alpha, a22, b2, b2, batch));
            go!(update(minus_one, b2, n2, alpha, b1, n1));
            tri(h, ex, true, left, upper, trans, unit, m1, w1, one, a11, b1, b1, batch)
        }
    } else if first_alone {
        // C2 reads both halves of B: written first, while B1 is unwritten.
        go!(tri(h, ex, false, left, upper, trans, unit, m2, w2, alpha, a22, b2, c2, batch));
        go!(update(alpha, b1, n1, one, c2, n2));
        tri(h, ex, false, left, upper, trans, unit, m1, w1, alpha, a11, b1, c1, batch)
    } else {
        go!(tri(h, ex, false, left, upper, trans, unit, m1, w1, alpha, a11, b1, c1, batch));
        go!(update(alpha, b2, n2, one, c1, n1));
        tri(h, ex, false, left, upper, trans, unit, m2, w2, alpha, a22, b2, c2, batch)
    }
}

// ---- geam_ex, numerics ----

/// D = the min-plus (`op` 0) or plus-min (1) product of op(A) (m x k) and op(B) (k x n), with beta C, in `ex`
/// (half, single or double: each operand of it).
pub fn geam_ex(
    h: &Handle,
    ex: i32,
    op: i32,
    ta: bool,
    tb: bool,
    (m, n, k): (i64, i64, i64),
    alpha: Sc,
    a: Op,
    b: Op,
    beta: Sc,
    c: Op,
    d: Op,
    batch: i64,
) -> rocblas_status {
    if empty(m * n, batch) {
        return rocblas_status_success;
    }
    let (ta, tb) = (i32::from(ta), i32::from(tb));
    let name = format!("zl_geam_ex_{}", suffix(ex));
    // SAFETY: zl_geam_ex's parameters.
    unsafe { launch(h, &name, elementwise(m * n, batch), &args![op, ta, tb, m, n, k, alpha, a, b, beta, c, d, batch]) }
}

/// Sets `flags` (four words on the device, zeroed) to whether the rows x cols matrix `m` (all of it: `fill` 0, its
/// upper triangle: 1, its lower: 2) has a NaN, a zero, an Inf, a denormal element (rocBLAS's
/// `rocblas_check_numerics_t`).
pub fn numerics(h: &Handle, rows: i64, cols: i64, fill: i32, m: Op, flags: u64, batch: i64) -> rocblas_status {
    if empty(rows * cols, batch) {
        return rocblas_status_success;
    }
    // SAFETY: zl_numerics's parameters.
    unsafe { launch(h, "zl_numerics", elementwise(rows * cols, batch), &args![rows, cols, fill, m, flags, batch]) }
}

// ---- banded and packed level 2, dgmm, geam ----

/// How a banded or packed matrix is stored (`blas.cu`'s Band): `mode` 0 a general band of `kl` sub- and `ku`
/// superdiagonals; 1, 2, 3 the symmetric, Hermitian or triangular matrix of a band triangle of `kl` diagonals; 4, 5,
/// 6 the same of a packed triangle.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub mode: i32,
    pub upper: i32,
    pub unit: i32,
    pub pad: i32,
    pub kl: i64,
    pub ku: i64,
}

impl Band {
    /// A general band (gbmv).
    pub fn general(kl: i64, ku: i64) -> Self {
        Self { mode: 0, upper: 0, unit: 0, pad: 0, kl, ku }
    }
    /// The symmetric (Hermitian: `herm`) matrix of a band triangle of `k` diagonals (sbmv, hbmv), or of a packed
    /// triangle (`packed`: spmv, hpmv).
    pub fn symmetric(packed: bool, upper: bool, herm: bool, k: i64) -> Self {
        let mode = if herm { 2 } else { 1 } + if packed { 3 } else { 0 };
        Self { mode, upper: upper.into(), unit: 0, pad: 0, kl: k, ku: k }
    }
    /// A triangular band of `k` diagonals (tbmv, tbsv), or a packed triangle (`packed`: tpmv, tpsv).
    pub fn triangular(packed: bool, upper: bool, unit: bool, k: i64) -> Self {
        let mode = if packed { 6 } else { 3 };
        Self { mode, upper: upper.into(), unit: unit.into(), pad: 0, kl: k, ku: k }
    }
}

/// y = alpha op(M) x + beta y, M banded or packed (m x n, or of order n), in `ex` (s, d, c, z).
pub fn bmv(
    h: &Handle,
    ex: i32,
    band: Band,
    trans: i32,
    m: i64,
    n: i64,
    alpha: Sc,
    a: Op,
    x: Op,
    beta: Sc,
    y: Op,
    batch: i64,
) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 || (alpha.is_zero() && beta.is_one()) {
        return rocblas_status_success;
    }
    let rows = if trans == 0 { m } else { n };
    let name = format!("zl_bmv_{}", suffix(ex));
    // SAFETY: zl_bmv's parameters.
    unsafe { launch(h, &name, elementwise(rows, batch), &args![band, trans, m, n, alpha, a, x, beta, y, batch]) }
}

/// x = op(M) x, M a triangular band or packed triangle of order n, through `w` (the device's workspace, n elements of
/// `ex` a batch), as rocBLAS's tbmv and tpmv compute from a copy of x.
pub fn btmv(h: &Handle, ex: i32, band: Band, trans: i32, n: i64, a: Op, x: Op, w: u64, batch: i64) -> rocblas_status {
    if n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let y = Op::strided(w as *const c_void, 0, 1, n, ex);
    let s = bmv(h, ex, band, trans, n, n, Sc::value(1.0, ex), a, x, Sc::value(0.0, ex), y, batch);
    if s != rocblas_status_success {
        return s;
    }
    // SAFETY: zl_trmv_copy's parameters; w holds n elements a batch.
    unsafe { launch(h, &format!("zl_trmv_copy_{}", suffix(ex)), elementwise(n, batch), &args![n, w, n, x, batch]) }
}

/// x = op(M)^-1 x, M a triangular band or packed triangle of order n, one block a batch.
pub fn bsv(h: &Handle, ex: i32, band: Band, trans: i32, n: i64, a: Op, x: Op, batch: i64) -> rocblas_status {
    if n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let shape = Launch { grid: (batch.min(65535) as u32, 1, 1), block: (256, 1, 1), shared: 0 };
    // SAFETY: zl_bsv's parameters.
    unsafe { launch(h, &format!("zl_bsv_{}", suffix(ex)), shape, &args![band, trans, n, a, x, batch]) }
}

/// The packed triangle AP of order n += alpha x x^T (spr), alpha x y^T + alpha y x^T (spr2: `y`), or their
/// Hermitian forms (hpr, hpr2: `herm`).
pub fn packed_r2(
    h: &Handle,
    ex: i32,
    herm: bool,
    upper: bool,
    n: i64,
    alpha: Sc,
    x: Op,
    y: Option<Op>,
    ap: Op,
    batch: i64,
) -> rocblas_status {
    if n <= 0 || batch <= 0 || alpha.is_zero() {
        return rocblas_status_success;
    }
    let (herm, two, upper) = (i32::from(herm), i32::from(y.is_some()), i32::from(upper));
    let y = y.unwrap_or(x);
    let name = format!("zl_packed_r2_{}", suffix(ex));
    // SAFETY: zl_packed_r2's parameters.
    unsafe { launch(h, &name, elementwise(n * n, batch), &args![herm, two, upper, n, alpha, x, y, ap, batch]) }
}

/// C = diag(x) A (`left`) or A diag(x), A and C m x n.
pub fn dgmm(h: &Handle, ex: i32, left: bool, m: i64, n: i64, a: Op, x: Op, c: Op, batch: i64) -> rocblas_status {
    if empty(m * n, batch) {
        return rocblas_status_success;
    }
    let left = i32::from(left);
    // SAFETY: zl_dgmm's parameters.
    unsafe {
        launch(h, &format!("zl_dgmm_{}", suffix(ex)), elementwise(m * n, batch), &args![left, m, n, a, x, c, batch])
    }
}

/// C = alpha op(A) + beta op(B), m x n; `inplace` 1 when C is A, 2 when C is B (rocBLAS's in-place kernels).
pub fn geam(
    h: &Handle,
    ex: i32,
    ta: i32,
    tb: i32,
    m: i64,
    n: i64,
    alpha: Sc,
    a: Op,
    beta: Sc,
    b: Op,
    c: Op,
    inplace: i32,
    batch: i64,
) -> rocblas_status {
    if empty(m * n, batch) {
        return rocblas_status_success;
    }
    let name = format!("zl_geam_{}", suffix(ex));
    // SAFETY: zl_geam's parameters.
    unsafe { launch(h, &name, elementwise(m * n, batch), &args![ta, tb, m, n, alpha, a, beta, b, c, inplace, batch]) }
}
