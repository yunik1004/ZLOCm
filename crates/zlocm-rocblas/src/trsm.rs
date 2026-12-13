//! rocBLAS 7.2.4's trsm and trtri (library/src/blas3: rocblas_trsm_kernels.hpp, rocblas_trsm_imp.hpp and its
//! batched forms, rocblas_trtri.hpp, rocblas_trtri_kernels.cpp, trtri_trsm.hpp; src64/blas3/rocblas_trsm_kernels_64.cpp):
//! their host algorithms, step for step, over the kernels of `kernels/trsm.cu` (rocBLAS's, ported) and `generic`'s
//! GEMM.
//!
//! trsm (`launcher`) solves as rocBLAS chooses: with B's column alone on the left, trsv; for k (A's order) at most 32
//! or m and n at most 64, the small substitution kernels (one per block size); for the sizes of rocBLAS's tables,
//! the block substitution (a kernel for each diagonal block, GEMMs between); else by inversion: A's diagonal blocks
//! of order 128 inverted (trtri's kernels and GEMMs, or the caller's inverse blocks, `supplied_invA`, when it gives
//! enough), then GEMMs with them and A's off-diagonal blocks, through a copy X of B (`rocblas_trsm_left`,
//! `rocblas_trsm_right`) or, for k a multiple of 128 not skinny, B's blocks in turn (`special_trsm_template`). Its
//! workspace is rocBLAS's (`rocblas_internal_trsm_workspace_size`, `csrc/trsm_workspace.hpp`), borrowed from the
//! handle as rocBLAS borrows it, with its smaller backup and `rocblas_status_perf_degraded` when the optimal size is
//! not there.
//!
//! trtri (`trtri`) inverts blocks of order 16 (`rocblas_trtri_small`), or blocks of order 32 then combines them by
//! doubling, two GEMMs a step (`rocblas_trtri_large`).
//!
//! rocBLAS's GEMMs are Tensile's; these are cuBLAS's or zlocm's kernel, so results agree to rounding, not bit for bit.
#![allow(clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::generic::{self, Op, Sc, esize, suffix, ty};
use crate::handle::{Handle, cu_ok, cuda_status, driver};
use std::ffi::c_void;
use zlocm_kernels::{Kernels, Shape, args};
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_diagonal_::*;
use zlocm_rocblas_sys::rocblas_fill_::*;
use zlocm_rocblas_sys::rocblas_operation_::*;
use zlocm_rocblas_sys::rocblas_side_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/trsm.fatbin")));

/// ROCBLAS_TRSM_NB: the order of trsm's inverted diagonal blocks.
pub const BLOCK: i64 = 128;
/// c_i64_grid_YZ_chunk: the batches of a launch of the `_64` functions.
const CHUNK: i64 = 65520;
const I32_MAX: i64 = i32::MAX as i64;

/// A scalar's value on the host: the bytes of an element, up to a double complex.
type Val = [u64; 2];

unsafe extern "C" {
    /// csrc/internal.cpp's: rocBLAS's choices of trsm's algorithm and sizes.
    fn zlocm_rb_trsm_sizes(
        t: i32,
        batched: i32,
        left: i32,
        trans: i32,
        m: i32,
        n: i32,
        batch: i32,
        supplied: i32,
        out: *mut usize,
    ) -> rocblas_status;
    fn zlocm_rb_trsm_blksize(t: i32, batched: i32, m: i32, n: i32) -> i32;
    fn zlocm_rb_trsm_use_special(
        t: i32,
        batched: i32,
        left: i32,
        trans: i32,
        m: i32,
        n: i32,
        batch: i32,
        supplied: i32,
    ) -> i32;
    fn zlocm_rb_trsm_use_substitution(left: i32, m: i32, n: i32, batch: i32) -> i32;
    fn zlocm_rb_trtri_temp_elements(n: i32, batch: i32) -> usize;
}

/// `Ok` statuses go on, others return.
macro_rules! ok {
    ($e:expr) => {
        let s = $e;
        if s != rocblas_status_success {
            return s;
        }
    };
}

/// A triangular solve: op(A) X = alpha B (`left`) or X op(A) = alpha B, A triangular (`upper` or lower, `unit`
/// diagonal or not), op 0 none, 1 transpose, 2 conjugate transpose, B m x n.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub left: bool,
    pub upper: bool,
    pub trans: i32,
    pub unit: bool,
    pub m: i64,
    pub n: i64,
}

impl Tri {
    /// A's order.
    fn k(&self) -> i64 {
        if self.left { self.m } else { self.n }
    }
}

/// trsm's workspace: whether it has the optimal size (else the backup's), its x and invA parts (device addresses),
/// and where in invA the inverse blocks start (`offset_invA`).
#[derive(Clone, Copy, Debug)]
pub struct Work {
    pub optimal: bool,
    pub x: u64,
    pub inv: u64,
    pub inv_off: i64,
}

// ---- launches ----

/// The grid's z dimension over `batch` batches: the kernels loop over the rest.
fn z(batch: i64) -> u32 {
    batch.clamp(1, 65535) as u32
}

/// A batch count as the kernels take it.
fn b32(batch: i64) -> i32 {
    batch.min(I32_MAX) as i32
}

/// Launches `name` with `shape` on the handle's stream (nothing for an empty grid), its dynamic shared memory
/// allowed past CUDA's default 48 KiB.
unsafe fn launch(h: &Handle, name: &str, shape: Shape, args: &[*const c_void]) -> rocblas_status {
    if shape.grid.0 == 0 || shape.grid.1 == 0 {
        return rocblas_status_success;
    }
    if shape.shared > 48 << 10 {
        const MAX_DYNAMIC_SHARED_SIZE_BYTES: i32 = 8;
        let f = match KERNELS.function(name) {
            Ok(f) => f,
            Err(e) => return cuda_status(e),
        };
        let d = match driver() {
            Ok(d) => d,
            Err(s) => return s,
        };
        // SAFETY: a function of the module, an attribute it has.
        let r = unsafe { (d.cuFuncSetAttribute)(f, MAX_DYNAMIC_SHARED_SIZE_BYTES, shape.shared as i32) };
        if r != 0 {
            return cuda_status(r);
        }
    }
    // SAFETY: the caller's.
    match unsafe { KERNELS.launch(name, shape, h.stream, args) } {
        Ok(()) => rocblas_status_success,
        Err(e) => cuda_status(e),
    }
}

/// The shared memory a block may have (rocBLAS's `getMaxSharedMemPerBlock`): the device's opt-in maximum.
fn max_shared(h: &Handle) -> i64 {
    const MAX_SHARED_MEMORY_PER_BLOCK_OPTIN: i32 = 97;
    let mut v = 0;
    match driver() {
        // SAFETY: writes the attribute.
        Ok(d) if unsafe { (d.cuDeviceGetAttribute)(&mut v, MAX_SHARED_MEMORY_PER_BLOCK_OPTIN, h.device) } == 0 => {
            i64::from(v)
        }
        _ => 48 << 10,
    }
}

/// The operand from `extra` elements further on.
fn plus(o: Op, extra: i64) -> Op {
    Op { off: o.off + extra, ..o }
}

/// The operand of batch `b` on, as batch 0.
fn from_batch(o: Op, b: i64) -> Op {
    if o.array != 0 { Op { p: o.p + 8 * b as u64, ..o } } else { Op { off: o.off + b * o.stride, ..o } }
}

/// The scalar of value `v`.
fn val(v: Val, ex: i32) -> Sc {
    Sc { p: 0, stride: 0, ty: ex, pad: 0, host: v }
}

/// The scalar's value on the host: read from the device when it is there (rocBLAS's copy and stream wait).
fn host_value(h: &Handle, s: Sc) -> Result<Val, rocblas_status> {
    if s.p == 0 {
        return Ok(s.host);
    }
    let d = driver()?;
    let mut v: Val = [0; 2];
    // SAFETY: an element of the type at the device address, read on the stream, which is waited for.
    unsafe {
        cu_ok((d.cuMemcpyDtoHAsync_v2)(v.as_mut_ptr().cast(), s.p, esize(s.ty) as usize, h.stream))?;
        cu_ok((d.cuStreamSynchronize)(h.stream))?;
    }
    Ok(v)
}

/// The shape of rocBLAS's copy and set kernels over a rows x cols matrix: 128 x 8 threads a block.
fn matrix_shape(rows: i64, cols: i64, batch: i64) -> Shape {
    Shape {
        grid: (((rows - 1) / 128 + 1) as u32, ((cols - 1) / 8 + 1).min(65535) as u32, z(batch)),
        block: (128, 8, 1),
        shared: 0,
    }
}

/// B = 0 (rocBLAS's `set_block_unit`).
fn zero(h: &Handle, ex: i32, m: i64, n: i64, b: Op, batch: i64) -> rocblas_status {
    if m <= 0 || n <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let batch32 = b32(batch);
    // SAFETY: zl_trsm_zero's parameters.
    unsafe { launch(h, &format!("zl_trsm_zero_{}", suffix(ex)), matrix_shape(m, n, batch), &args![m, n, b, batch32]) }
}

/// D = C, rows x cols (rocBLAS's `rocblas_copy_block_unit`).
fn copy(h: &Handle, ex: i32, rows: i64, cols: i64, c: Op, d: Op, batch: i64) -> rocblas_status {
    if rows <= 0 || cols <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let batch32 = b32(batch);
    // SAFETY: zl_trsm_copy's parameters.
    unsafe {
        launch(
            h,
            &format!("zl_trsm_copy_{}", suffix(ex)),
            matrix_shape(rows, cols, batch),
            &args![rows, cols, c, d, batch32],
        )
    }
}

// ---- rocBLAS's choices ----

/// rocBLAS's workspace sizes (`rocblas_internal_trsm_workspace_size`, the batched one for arrays of pointers):
/// x, x's array, invA, invA's array, x's backup; `rocblas_status_continue` when trsm needs none.
pub fn sizes(ex: i32, batched: bool, t: &Tri, batch: i64, supplied: i64) -> (rocblas_status, [usize; 5]) {
    let mut out = [0usize; 5];
    // SAFETY: five sizes written.
    let s = unsafe {
        zlocm_rb_trsm_sizes(
            ex,
            i32::from(batched),
            i32::from(t.left),
            t.trans,
            t.m as i32,
            t.n as i32,
            batch as i32,
            supplied as i32,
            out.as_mut_ptr(),
        )
    };
    (s, out)
}

/// The sizes of the `_64` functions (`rocblas_internal_trsm_workspace_size_64`): the 32-bit ones for
/// [`CHUNK`] batches at most, none when a size does not fit 32 bits.
pub fn sizes_64(
    ex: i32,
    batched: bool,
    t: &Tri,
    lda: i64,
    ldb: i64,
    batch: i64,
    supplied: i64,
) -> (rocblas_status, [usize; 5]) {
    if t.n <= I32_MAX && t.m < I32_MAX && lda < I32_MAX && ldb < I32_MAX && supplied < I32_MAX {
        return sizes(ex, batched, t, batch.min(CHUNK), supplied);
    }
    (rocblas_status_continue, [0; 5])
}

/// rocBLAS's `rocblas_internal_trtri_temp_elements`.
pub fn trtri_temp_elements(n: i64, batch: i64) -> usize {
    // SAFETY: a pure function.
    unsafe { zlocm_rb_trtri_temp_elements(n as i32, batch as i32) }
}

// ---- trtri ----

/// The strict lower (`upper`, rocBLAS's fill argument) or upper triangle of each of `sub_batch` n x n matrices of
/// `a` (`sub_stride` apart) zeroed (`rocblas_trtri_fill`).
fn fill(
    h: &Handle,
    ex: i32,
    upper: bool,
    n: i64,
    lda: i64,
    sub_stride: i64,
    a: Op,
    sub_batch: i64,
    batch: i64,
) -> rocblas_status {
    let elems = n * (n - 1) / 2;
    let blocks = (elems * sub_batch + 127) / 128;
    if blocks <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let shape = Shape { grid: (blocks.min(u32::MAX as i64) as u32, 1, z(batch)), block: (128, 1, 1), shared: 0 };
    let (upper, n32, sub32, batch32) = (i32::from(upper), n as i32, sub_batch as i32, b32(batch));
    // SAFETY: zl_trtri_fill's parameters.
    unsafe {
        launch(
            h,
            &format!("zl_trtri_fill_{}", suffix(ex)),
            shape,
            &args![upper, n32, elems, lda, sub_stride, a, sub32, batch32],
        )
    }
}

/// rocblas_trtri_gemm_block: for each batch in turn (C may be one temporary), C = A invA1 (M x N, N x N) then
/// invA2c = -invA2a C (M x M), over `subs` sub-blocks (`sub_a`, `sub_inv`, `sub_c` apart).
fn gemm_block(
    h: &Handle,
    ex: i32,
    mm: i64,
    nn: i64,
    a: Op,
    sub_a: i64,
    inv1: Op,
    inv2a: Op,
    inv2c: Op,
    sub_inv: i64,
    c: Op,
    sub_c: i64,
    batch: i64,
    subs: i64,
) -> rocblas_status {
    let (one, zero, neg) = (Sc::value(1.0, ex), Sc::value(0.0, ex), Sc::value(-1.0, ex));
    for b in 0..batch {
        let (a, inv1, inv2a, inv2c, c) =
            (from_batch(a, b), from_batch(inv1, b), from_batch(inv2a, b), from_batch(inv2c, b), from_batch(c, b));
        ok!(gemm_subs(h, ex, mm, nn, nn, one, a, sub_a, inv1, sub_inv, zero, c, sub_c, subs));
        ok!(gemm_subs(h, ex, mm, nn, mm, neg, inv2a, sub_inv, c, sub_c, zero, inv2c, sub_inv, subs));
    }
    rocblas_status_success
}

/// C = alpha A B + beta C over `subs` sub-blocks (`sa`, `sb`, `sc` apart) of batch 0 of the operands: one strided
/// GEMM, or one a sub-block for arrays of pointers.
fn gemm_subs(
    h: &Handle,
    ex: i32,
    m: i64,
    n: i64,
    k: i64,
    alpha: Sc,
    a: Op,
    sa: i64,
    b: Op,
    sb: i64,
    beta: Sc,
    c: Op,
    sc: i64,
    subs: i64,
) -> rocblas_status {
    if a.array == 0 && b.array == 0 && c.array == 0 {
        let (a, b, c) = (Op { stride: sa, ..a }, Op { stride: sb, ..b }, Op { stride: sc, ..c });
        return generic::gemm(h, ex, 0, 0, m, n, k, alpha, a, b, beta, c, subs);
    }
    for s in 0..subs {
        ok!(generic::gemm(h, ex, 0, 0, m, n, k, alpha, plus(a, s * sa), plus(b, s * sb), beta, plus(c, s * sc), 1));
    }
    rocblas_status_success
}

/// rocblas_internal_trtri_template (NB 16): inv = A^-1, A n x n triangular, for each batch and each of its
/// `sub_batch` matrices (`sub_a`, `sub_inv` apart); `c` the GEMMs' temporary of rocBLAS's
/// `rocblas_internal_trtri_temp_elements` (its batch stride 0: one for all, used in turn).
pub fn trtri(
    h: &Handle,
    ex: i32,
    upper: bool,
    unit: bool,
    n: i64,
    a: Op,
    sub_a: i64,
    inv: Op,
    sub_inv: i64,
    batch: i64,
    sub_batch: i64,
    c: Op,
) -> rocblas_status {
    if n <= 0 || sub_batch <= 0 || batch <= 0 {
        return rocblas_status_success;
    }
    let es = esize(ex) as u32;
    let (lower, unit32, batch32, sfx) = (i32::from(!upper), i32::from(unit), b32(batch), suffix(ex));
    if n <= 16 {
        // rocblas_trtri_small. rocBLAS fills with batch stride 0 (batch 0's matrices again and again); here each
        // batch's.
        ok!(fill(h, ex, !upper, n, inv.ld, n * inv.ld, inv, sub_batch, batch));
        let n32 = n as i32;
        let shape = Shape { grid: (sub_batch as u32, 1, z(batch)), block: (16, 1, 1), shared: 16 * 16 * es };
        // SAFETY: zl_trtri_small's parameters.
        return unsafe {
            launch(
                h,
                &format!("zl_trtri_small_{sfx}"),
                shape,
                &args![lower, unit32, n32, a, sub_a, inv, sub_inv, batch32],
            )
        };
    }
    // rocblas_trtri_large: the diagonal blocks of order 32, then the remainder's.
    const NB: i64 = 16;
    const IB: i64 = NB * 2;
    let (lda, ldi) = (a.ld, inv.ld);
    let n32 = n as i32;
    let shape = Shape { grid: ((n / IB * sub_batch) as u32, 1, z(batch)), block: (256, 1, 1), shared: 4 * 256 * es };
    // SAFETY: zl_trtri_diagonal's parameters.
    ok!(unsafe {
        launch(
            h,
            &format!("zl_trtri_diagonal_{sfx}"),
            shape,
            &args![lower, unit32, n32, a, sub_a, inv, sub_inv, batch32],
        )
    });
    let remainder = n - (n / IB) * IB;
    if remainder > 0 {
        let (a2, inv2) = (plus(a, (n - remainder) * (1 + lda)), plus(inv, (n - remainder) * (1 + ldi)));
        let rem32 = remainder as i32;
        let shape = Shape { grid: (sub_batch as u32, 1, z(batch)), block: (rem32 as u32, 1, 1), shared: 32 * 32 * es };
        // SAFETY: zl_trtri_remainder's parameters.
        ok!(unsafe {
            launch(
                h,
                &format!("zl_trtri_remainder_{sfx}"),
                shape,
                &args![lower, unit32, rem32, a2, sub_a, inv2, sub_inv, batch32],
            )
        });
    }
    // rocBLAS returns here for n up to 32, the other triangle as it was; here it is zeroed, as for every other n.
    ok!(fill(h, ex, !upper, n, ldi, n * ldi, inv, sub_batch, batch));
    if n <= IB {
        return rocblas_status_success;
    }
    // Doubling: blocks of order current_n paired into blocks of twice it.
    let mut current_n = IB;
    while current_n * 2 <= n {
        let cur = current_n;
        let tiles = n / cur / 2;
        let offsets = |tile: i64, tile_a: i64, tile_inv: i64| {
            let a_off = if upper { cur * lda + tile * tile_a } else { cur + tile * tile_a };
            let i1 = if upper { cur * ldi + cur + tile * tile_inv } else { tile * tile_inv };
            let i2 = if upper { tile * tile_inv } else { cur * ldi + cur + tile * tile_inv };
            let i3 = if upper { cur * ldi + tile * tile_inv } else { cur + tile * tile_inv };
            (a_off, i1, i2, i3)
        };
        if tiles > sub_batch {
            for i in 0..sub_batch {
                let (ao, i1, i2, i3) = offsets(i, sub_a, sub_inv);
                let co = if upper { (n - cur * tiles) + i * sub_inv } else { (n - cur) * ldi + i * sub_inv };
                ok!(gemm_block(
                    h,
                    ex,
                    cur,
                    cur,
                    plus(a, ao),
                    2 * cur * lda + 2 * cur,
                    plus(inv, i1),
                    plus(inv, i2),
                    plus(inv, i3),
                    2 * cur * ldi + 2 * cur,
                    plus(inv, co),
                    cur,
                    batch,
                    tiles,
                ));
            }
        } else {
            for i in 0..tiles {
                let (ao, i1, i2, i3) = offsets(i, 2 * cur * lda + 2 * cur, 2 * cur * ldi + 2 * cur);
                let co = if upper { (n - cur * tiles) + i * cur } else { (n - cur) * ldi + i * cur };
                ok!(gemm_block(
                    h,
                    ex,
                    cur,
                    cur,
                    plus(a, ao),
                    sub_a,
                    plus(inv, i1),
                    plus(inv, i2),
                    plus(inv, i3),
                    sub_inv,
                    plus(inv, co),
                    sub_inv,
                    batch,
                    sub_batch,
                ));
            }
        }
        current_n *= 2;
    }
    ok!(fill(h, ex, !upper, n, ldi, n * ldi, inv, sub_batch, batch));
    // The remainder past the doubled blocks: a power of 2, then odd parts, each joined to what precedes it, through
    // the temporary.
    let po2 = |x: i64| x > 0 && x & (x - 1) == 0;
    let previous_po2 = |x: i64| if x > 0 { 1i64 << (63 - x.leading_zeros()) } else { 0 };
    let mut remainder = (n / IB) * IB - current_n;
    if !po2(remainder) {
        remainder = previous_po2(remainder);
    }
    let mut odd = n - current_n - remainder;
    let join = |cur: i64, rows: i64| {
        let ao = if upper { cur * lda } else { cur };
        let i1 = if upper { cur * ldi + cur } else { 0 };
        let i2 = if upper { 0 } else { cur * ldi + cur };
        let i3 = if upper { cur * ldi } else { cur };
        let (mm, nn) = if upper { (cur, rows) } else { (rows, cur) };
        let c = Op { ld: mm, ..c };
        gemm_block(h, ex, mm, nn, plus(a, ao), 0, plus(inv, i1), plus(inv, i2), plus(inv, i3), 0, c, 0, batch, 1)
    };
    if remainder > 0 {
        ok!(join(current_n, remainder));
    }
    while odd > 0 {
        let cur = n - odd;
        let next = if !po2(odd) && odd > IB { n - cur - previous_po2(odd) } else { 0 };
        odd -= next;
        ok!(join(cur, odd));
        odd = next;
    }
    rocblas_status_success
}

/// rocblas_trtri_trsm_template (NB 128): the inverses of A's diagonal blocks of order 128 (the last one smaller), in
/// `inv`'s 128 x 128 blocks (leading dimension 128); `c` the temporary.
fn trtri_trsm(
    h: &Handle,
    ex: i32,
    c: Op,
    upper: bool,
    unit: bool,
    n: i64,
    a: Op,
    inv: Op,
    batch: i64,
) -> rocblas_status {
    const NB: i64 = BLOCK;
    const IB: i64 = 16;
    const JB: i64 = IB * 4;
    if n == 0 {
        return rocblas_status_success;
    }
    let lda = a.ld;
    let inv = Op { ld: NB, ..inv };
    let subs = n / NB;
    if subs > 0 {
        let es = esize(ex) as u32;
        let (lower, unit32, batch32) = (i32::from(!upper), i32::from(unit), b32(batch));
        let shape = Shape { grid: ((subs * 4) as u32, 1, z(batch)), block: (256, 1, 1), shared: 4 * 256 * es };
        // SAFETY: zl_trtri_trsm's parameters.
        ok!(unsafe {
            launch(h, &format!("zl_trtri_trsm_{}", suffix(ex)), shape, &args![lower, unit32, a, inv, batch32])
        });
        ok!(fill(h, ex, !upper, NB, NB, NB * NB, inv, subs, batch));
        let (sub_a, sub_inv, sub_c) = (NB * lda + NB, NB * NB, JB * JB);
        let c = Op { ld: JB, stride: 0, ..c };
        let steps = [
            (
                IB * 2,
                if upper { IB * 2 * lda } else { IB * 2 },
                if upper { IB * 2 * NB + IB * 2 } else { 0 },
                if upper { 0 } else { IB * 2 * NB + IB * 2 },
                if upper { IB * 2 * NB } else { IB * 2 },
            ),
            (
                IB * 2,
                if upper { IB * 6 * lda + IB * 4 } else { IB * 4 * lda + IB * 6 },
                if upper { IB * 6 * NB + IB * 6 } else { IB * 4 * NB + IB * 4 },
                if upper { IB * 4 * NB + IB * 4 } else { IB * 6 * NB + IB * 6 },
                if upper { IB * 6 * NB + IB * 4 } else { IB * 4 * NB + IB * 6 },
            ),
            (
                JB,
                if upper { JB * lda } else { JB },
                if upper { JB * NB + JB } else { 0 },
                if upper { 0 } else { JB * NB + JB },
                if upper { JB * NB } else { JB },
            ),
        ];
        for (order, ao, i1, i2, i3) in steps {
            ok!(gemm_block(
                h,
                ex,
                order,
                order,
                plus(a, ao),
                sub_a,
                plus(inv, i1),
                plus(inv, i2),
                plus(inv, i3),
                sub_inv,
                c,
                sub_c,
                batch,
                subs,
            ));
        }
    }
    let rem = n - subs * NB;
    if rem > 0 {
        let inv_rem = plus(inv, subs * NB * NB);
        ok!(fill(h, ex, !upper, rem, NB, 0, inv_rem, 1, batch));
        let a_rem = plus(a, subs * NB * lda + subs * NB);
        ok!(trtri(h, ex, upper, unit, rem, a_rem, 0, inv_rem, 0, batch, 1, c));
    }
    rocblas_status_success
}

// ---- trsm ----

/// rocblas_trsm_small: the substitution kernels of block size NB (4 to 32 in steps of 4, then 64) for k at most 64.
fn small(h: &Handle, ex: i32, t: &Tri, alpha: Val, a: Op, b: Op, batch: i64) -> rocblas_status {
    let k = t.k();
    let nb: i64 = if k <= 32 { ((k + 3) / 4 * 4).max(4) } else { 64 };
    let es = esize(ex) as u32;
    let (lower, trans, unit) = (i32::from(!t.upper), t.trans, i32::from(t.unit));
    let (m32, n32, batch32) = (t.m as i32, t.n as i32, b32(batch));
    let sfx = suffix(ex);
    let blocks = |x: i64| ((x - 1) / nb + 1) as u32;
    let nb32 = nb as u32;
    let (name, x, shared) = if nb == 64 && ex == ty::Z {
        // rocblas_trsm_small_64_{left,right}_device: A from global memory.
        let side = if t.left { "left" } else { "right" };
        (format!("zl_trsm_small64_{side}_z"), blocks(if t.left { t.n } else { t.m }), nb32 * nb32 * es)
    } else if t.left {
        let rows = match (t.trans == 0, t.upper) {
            (true, true) => 12,
            (true, false) | (false, true) => 16,
            (false, false) => 8,
        };
        let shared_b = t.n > 2 * nb && t.m > rows;
        let name = format!("zl_trsm_small_left{}_{sfx}_{nb}", if shared_b { "_shared" } else { "" });
        (name, blocks(t.n), if shared_b { 2 } else { 1 } * nb32 * nb32 * es)
    } else {
        (format!("zl_trsm_small_right_{sfx}_{nb}"), blocks(t.m), 2 * nb32 * nb32 * es)
    };
    let shape = Shape { grid: (x, 1, z(batch)), block: (nb32, 1, 1), shared };
    // SAFETY: the small kernels' parameters.
    unsafe { launch(h, &name, shape, &args![lower, trans, unit, m32, n32, alpha, a, b, batch32]) }
}

/// rocblas_trsm_small_substitution: diagonal blocks of order `blk` solved by the block substitution kernels, the rest
/// of B updated by a GEMM after each.
fn substitution(h: &Handle, ex: i32, t: &Tri, alpha: Val, a: Op, b: Op, batch: i64, blk: i64) -> rocblas_status {
    let (left, transa, upper, unit) = (t.left, t.trans != 0, t.upper, t.unit);
    let transb = (!upper && transa) || (upper && !transa);
    let (m, n, lda, ldb) = (t.m, t.n, a.ld, b.ld);
    let (k, k2) = if left { (n, m) } else { (m, n) };
    let forward =
        (left && ((!transa && !upper) || (transa && upper))) || (!left && ((transa && !upper) || (!transa && upper)));
    let es = esize(ex);
    let max_mem = max_shared(h);
    let one = Sc::value(1.0, ex).host;
    let neg = Sc::value(-1.0, ex);
    let name = format!("zl_trsm_substitution_{}", suffix(ex));
    let flags = [i32::from(forward), t.trans, i32::from(upper), i32::from(transb), i32::from(unit)];
    let batch32 = b32(batch);
    let kernel = |nbx: i64, al: Val, offa: i64, offb: i64| {
        let rows = 1024 / nbx;
        let blocks = (k - 1) / rows + 1;
        let mut smem = (rows + nbx * nbx) * es;
        let shared_a = max_mem >= smem;
        if !shared_a {
            smem = rows * es;
        }
        let shape = Shape {
            grid: (1, blocks.min(u32::MAX as i64) as u32, z(batch)),
            block: (nbx as u32, rows as u32, 1),
            shared: smem as u32,
        };
        let (aa, bb, sa) = (plus(a, offa), plus(b, offb), i32::from(shared_a));
        let [f0, f1, f2, f3, f4] = flags;
        // SAFETY: zl_trsm_substitution's parameters.
        unsafe { launch(h, &name, shape, &args![f0, f1, f2, f3, f4, nbx, k, al, aa, bb, batch32, sa]) }
    };
    let mut j = 0;
    while j < k2 - blk {
        let jn = j + blk;
        let al = if j == 0 { alpha } else { one };
        let (offa_g, offb_g, offc_g);
        if forward {
            offa_g = if left {
                if !transa { j * lda + jn } else { j + jn * lda }
            } else if !transa {
                j + jn * lda
            } else {
                j * lda + jn
            };
            offb_g = if left { j } else { j * ldb };
            offc_g = if left { jn } else { jn * ldb };
            ok!(kernel(blk, al, j * lda + j, if left { j } else { j * ldb }));
        } else {
            let offa_s = if left { (m - jn) * lda + (m - jn) } else { (n - jn) * lda + (n - jn) };
            let offb_s = if left { m - jn } else { (n - jn) * ldb };
            offa_g = if left {
                if !transa { (m - jn) * lda } else { m - jn }
            } else if !transa {
                n - jn
            } else {
                (n - jn) * lda
            };
            offb_g = if left { m - jn } else { (n - jn) * ldb };
            offc_g = 0;
            ok!(kernel(blk, al, offa_s, offb_s));
        }
        let (ta, tb) = if left { (t.trans, 0) } else { (0, t.trans) };
        let (gm, gn) = if left { (m - jn, n) } else { (m, n - jn) };
        let (ga, gb) = if left { (plus(a, offa_g), plus(b, offb_g)) } else { (plus(b, offb_g), plus(a, offa_g)) };
        ok!(generic::gemm(h, ex, ta, tb, gm, gn, blk, neg, ga, gb, val(al, ex), plus(b, offc_g), batch));
        j += blk;
    }
    let al = if j == 0 { alpha } else { one };
    if forward { kernel(k2 - j, al, j * lda + j, if left { j } else { j * ldb }) } else { kernel(k2 - j, al, 0, 0) }
}

/// rocblas_trsm_left and rocblas_trsm_right: X (m x n, leading dimension m) = op(A)^-1 alpha B a block row (left)
/// or column (right) of 128 at a time through the inverse blocks, B's other blocks updated by GEMMs.
fn by_blocks(h: &Handle, ex: i32, t: &Tri, alpha: Sc, a: Op, b: Op, batch: i64, inv: Op, x: Op) -> rocblas_status {
    let (m, n, k, lda, ldb, tr) = (t.m, t.n, t.k(), a.ld, b.ld, t.trans);
    let (one, zero, neg) = (Sc::value(1.0, ex), Sc::value(0.0, ex), Sc::value(-1.0, ex));
    let inv_at = |i: i64| plus(inv, i * BLOCK);
    // X's (or B's) rows (left) or columns (right) from i on.
    let xs = |i: i64| plus(x, if t.left { i } else { i * m });
    let bs = |i: i64| plus(b, if t.left { i } else { i * ldb });
    // The diagonal block at i (order jb): X_i = op(invA_i) alpha_i B_i, or B_i alpha_i op(invA_i).
    let solve = |i: i64, jb: i64, al: Sc| {
        if t.left {
            generic::gemm(h, ex, tr, 0, jb, n, jb, al, inv_at(i), bs(i), zero, xs(i), batch)
        } else {
            generic::gemm(h, ex, 0, tr, m, jb, jb, al, bs(i), inv_at(i), zero, xs(i), batch)
        }
    };
    // B_dst = beta B_dst - op(A at a_off) X_i (or X_i op(A)): `count` rows (columns) of B at `dst`, `kk` of X.
    let update = |i: i64, kk: i64, count: i64, a_off: i64, beta: Sc, dst: Op| {
        if t.left {
            generic::gemm(h, ex, tr, 0, count, n, kk, neg, plus(a, a_off), xs(i), beta, dst, batch)
        } else {
            generic::gemm(h, ex, 0, tr, m, count, kk, neg, xs(i), plus(a, a_off), beta, dst, batch)
        }
    };
    let forward = if t.left { (tr == 0) != t.upper } else { (tr == 0) == t.upper };
    if forward {
        // Left lower N, left upper T, right upper N, right lower T: from the first block on; A's block below (after)
        // the diagonal block at i.
        let a_off = |i: i64| match (t.left, tr == 0) {
            (true, true) | (false, false) => BLOCK + i + i * lda,
            _ => i + (i + BLOCK) * lda,
        };
        ok!(solve(0, BLOCK.min(k), alpha));
        if BLOCK < k {
            ok!(update(0, BLOCK, k - BLOCK, a_off(0), alpha, bs(BLOCK)));
            let mut i = BLOCK;
            while i < k {
                ok!(solve(i, (k - i).min(BLOCK), one));
                if i + BLOCK >= k {
                    break;
                }
                ok!(update(i, BLOCK, k - i - BLOCK, a_off(i), one, bs(i + BLOCK)));
                i += BLOCK;
            }
        }
    } else {
        // The others: from the last block (k % 128 or 128) back; A's block above (before) the diagonal block at i.
        let a_off = |i: i64| match (t.left, tr == 0) {
            (true, true) | (false, false) => i * lda,
            _ => i,
        };
        let jb = if k % BLOCK == 0 { BLOCK } else { k % BLOCK };
        let mut i = k - jb;
        ok!(solve(i, jb, alpha));
        if i - BLOCK >= 0 {
            ok!(update(i, jb, i, a_off(i), alpha, b));
            i = k - jb - BLOCK;
            while i >= 0 {
                ok!(solve(i, BLOCK, one));
                if i - BLOCK < 0 {
                    break;
                }
                ok!(update(i, BLOCK, i, a_off(i), one, b));
                i -= BLOCK;
            }
        }
    }
    rocblas_status_success
}

/// special_trsm_template: for k a multiple of 128, B's `chunk` columns (left) or rows (right) at a time, each block
/// of 128 in turn copied to X, updated by the blocks solved before and solved into B with its inverse block.
fn special(
    h: &Handle,
    ex: i32,
    t: &Tri,
    alpha: Sc,
    a: Op,
    b: Op,
    batch: i64,
    inv: Op,
    chunk: i64,
    x: Op,
) -> rocblas_status {
    let (lda, ldb, tr) = (a.ld, b.ld, t.trans);
    let (one, zero, neg) = (Sc::value(1.0, ex), Sc::value(0.0, ex), Sc::value(-1.0, ex));
    let parity = (tr == 0) ^ t.upper;
    let k = t.k();
    let blocks = k / BLOCK;
    let bsize = if t.left { t.n } else { t.m };
    let chunks = 1 + (bsize - 1) / chunk;
    for w in 0..chunks {
        let width = (bsize - w * chunk).min(chunk);
        for r in 0..blocks {
            let q = blocks - 1 - r;
            let first = if r > 0 { one } else { alpha };
            if t.left {
                let j = if parity { r } else { q };
                let x = Op { ld: BLOCK, ..x };
                ok!(copy(h, ex, BLOCK, width, plus(b, j * BLOCK + w * chunk * ldb), x, batch));
                if r > 0 {
                    let offb = if parity { w * chunk * ldb } else { w * chunk * ldb + (q + 1) * BLOCK };
                    let offa = match (tr == 0, parity) {
                        (true, true) => r * BLOCK,
                        (true, false) => BLOCK * (q * lda + q + lda),
                        (false, true) => r * BLOCK * lda,
                        (false, false) => BLOCK * (q * lda + q + 1),
                    };
                    let (aa, bb) = (plus(a, offa), plus(b, offb));
                    ok!(generic::gemm(h, ex, tr, 0, BLOCK, width, r * BLOCK, neg, aa, bb, alpha, x, batch));
                }
                let (ib, dst) = (plus(inv, j * BLOCK * BLOCK), plus(b, w * chunk * ldb + j * BLOCK));
                ok!(generic::gemm(h, ex, tr, 0, BLOCK, width, BLOCK, first, ib, x, zero, dst, batch));
            } else {
                let j = if parity { q } else { r };
                let x = Op { ld: width, ..x };
                ok!(copy(h, ex, width, BLOCK, plus(b, j * BLOCK * ldb + w * chunk), x, batch));
                if r > 0 {
                    let offb = if parity { w * chunk + (q + 1) * BLOCK * ldb } else { w * chunk };
                    let offa = match (tr == 0, parity) {
                        (true, true) => BLOCK * (q * lda + q + 1),
                        (true, false) => r * BLOCK * lda,
                        (false, true) => BLOCK * (q * lda + q + lda),
                        (false, false) => r * BLOCK,
                    };
                    let (bb, aa) = (plus(b, offb), plus(a, offa));
                    ok!(generic::gemm(h, ex, 0, tr, width, BLOCK, r * BLOCK, neg, bb, aa, alpha, x, batch));
                }
                // rocBLAS writes this chunk at w * chunk * ldb + j * 128 * ldb, past its rows when there are several
                // chunks (the backup workspace); its rows are w * chunk on.
                let (ib, dst) = (plus(inv, j * BLOCK * BLOCK), plus(b, w * chunk + j * BLOCK * ldb));
                ok!(generic::gemm(h, ex, 0, tr, width, BLOCK, BLOCK, first, x, ib, zero, dst, batch));
            }
        }
    }
    rocblas_status_success
}

/// rocblas_internal_trsm_launcher: B = alpha op(A)^-1 B or alpha B op(A)^-1 for each batch, as rocBLAS chooses (see
/// the module), `w` rocBLAS's workspace when inverting, `supplied` the caller's inverse blocks (leading dimension
/// 128, `supplied_size` elements a batch) if any.
pub fn launcher(
    h: &Handle,
    ex: i32,
    batched: bool,
    t: Tri,
    alpha: Sc,
    a: Op,
    b: Op,
    batch: i64,
    w: Work,
    supplied: Option<Op>,
    supplied_size: i64,
) -> rocblas_status {
    if batch == 0 {
        return rocblas_status_success;
    }
    let mut t = t;
    if !generic::complex(ex) && t.trans == 2 {
        t.trans = 1;
    }
    let (k, m, n) = (t.k(), t.m, t.n);
    if n == 1 && t.left {
        // rocblas_internal_trsv_substitution_template: x = alpha x solved by trsv.
        let x = Op { ld: 1, ..b };
        ok!(generic::scal(h, ex, m, alpha, x, batch));
        return generic::trsv(h, ex, t.upper, t.trans, t.unit, m, a, x, batch);
    }
    if alpha.p != 0 && h.capturing() == Ok(true) {
        // rocBLAS reads alpha back here with a stream synchronization, which a capture refuses; this solves without
        // it (generic's recursive trsm on the GEMM), so a capture stays capturable.
        return generic::trsm(h, ex, t.left, t.upper, t.trans, t.unit, m, n, alpha, a, b, batch);
    }
    let alpha_h = match host_value(h, alpha) {
        Ok(v) => v,
        Err(s) => return s,
    };
    if val(alpha_h, ex).is_zero() {
        return zero(h, ex, m, n, b, batch);
    }
    if k <= 32 || (m <= 64 && n <= 64) {
        return small(h, ex, &t, alpha_h, a, b, batch);
    }
    let (m32, n32, batch32) = (m as i32, n as i32, b32(batch));
    let (bm, bn) = if t.left { (m32, n32) } else { (n32, m32) };
    // SAFETY: pure functions.
    let (blksize, use_sub) = unsafe {
        (
            zlocm_rb_trsm_blksize(ex, i32::from(batched), bm, bn),
            zlocm_rb_trsm_use_substitution(i32::from(t.left), m32, n32, batch32) != 0,
        )
    };
    if use_sub && blksize != 0 {
        return substitution(h, ex, &t, alpha_h, a, b, batch, i64::from(blksize));
    }
    let mut perf = rocblas_status_success;
    let mut supplied = supplied;
    if supplied.is_some() && supplied_size / BLOCK < k {
        perf = rocblas_status_perf_degraded;
        supplied = None;
    }
    let inv = match supplied {
        Some(s) => Op { ld: BLOCK, ..s },
        None => {
            let inv = Op { p: w.inv, off: w.inv_off, ld: BLOCK, stride: BLOCK * k, array: 0, ty: ex };
            let c = Op { p: w.x, off: 0, ld: 0, stride: 0, array: 0, ty: ex };
            ok!(trtri_trsm(h, ex, c, t.upper, t.unit, k, a, inv, batch));
            inv
        }
    };
    // SAFETY: a pure function.
    let special_kernel = unsafe {
        zlocm_rb_trsm_use_special(
            ex,
            i32::from(batched),
            i32::from(t.left),
            t.trans,
            m32,
            n32,
            batch32,
            supplied_size as i32,
        )
    } != 0;
    let chunk = if w.optimal { m + n - k } else { 1 };
    let x_els = if special_kernel { BLOCK * chunk } else { m * n };
    let x = Op { p: w.x, off: 0, ld: m, stride: x_els, array: 0, ty: ex };
    let alpha = val(alpha_h, ex);
    let s = if special_kernel {
        special(h, ex, &t, alpha, a, b, batch, inv, chunk, x)
    } else {
        ok!(by_blocks(h, ex, &t, alpha, a, b, batch, inv, x));
        copy(h, ex, m, n, x, b, batch)
    };
    if s == rocblas_status_success { perf } else { s }
}

/// rocblas_internal_trsm_launcher_64: [`launcher`] over [`CHUNK`] batches at a time, the block substitution (blocks
/// of 64) for sizes past 32 bits.
pub fn launcher_64(
    h: &Handle,
    ex: i32,
    batched: bool,
    t: Tri,
    alpha: Sc,
    a: Op,
    b: Op,
    batch: i64,
    w: Work,
    supplied: Option<Op>,
    supplied_size: i64,
) -> rocblas_status {
    if t.m == 0 || t.n == 0 || batch == 0 {
        return rocblas_status_success;
    }
    if (t.m > I32_MAX && t.left) || (t.n > I32_MAX && !t.left) {
        return rocblas_status_invalid_size;
    }
    let fits = t.n <= I32_MAX && t.m < I32_MAX && a.ld < I32_MAX && b.ld < I32_MAX && supplied_size < I32_MAX;
    if fits && batch < CHUNK {
        return launcher(h, ex, batched, t, alpha, a, b, batch, w, supplied, supplied_size);
    }
    let mut result = rocblas_status_success;
    let mut base = 0;
    while base < batch {
        let count = (batch - base).min(CHUNK);
        let (a, b) = (from_batch(a, base), from_batch(b, base));
        let s = if fits {
            launcher(h, ex, batched, t, alpha, a, b, count, w, supplied.map(|s| from_batch(s, base)), supplied_size)
        } else {
            let mut t = t;
            if !generic::complex(ex) && t.trans == 2 {
                t.trans = 1;
            }
            match host_value(h, alpha) {
                Ok(v) if val(v, ex).is_zero() => zero(h, ex, t.m, t.n, b, count),
                Ok(v) => substitution(h, ex, &t, v, a, b, count, 64),
                Err(s) => s,
            }
        };
        if s == rocblas_status_perf_degraded {
            result = s;
        } else if s != rocblas_status_success {
            return s;
        }
        base += CHUNK;
    }
    result
}

/// rocBLAS's internal trsm templates (`rocblas_internal_trsm{,_batched}_template{,_64}`): [`launcher`] with the
/// caller's workspace; what it does not give (null) when rocBLAS's sizes ask for it is borrowed from the handle.
pub fn internal(
    h: &mut Handle,
    ex: i32,
    batched: bool,
    wide: bool,
    t: Tri,
    alpha: Sc,
    a: Op,
    b: Op,
    batch: i64,
    optimal: bool,
    w_x: u64,
    w_inv: u64,
    supplied: Op,
    supplied_size: i64,
) -> rocblas_status {
    if batch <= 0 || t.m <= 0 || t.n <= 0 {
        return rocblas_status_success;
    }
    let (status, sizes) = if wide {
        sizes_64(ex, batched, &t, a.ld, b.ld, batch, supplied_size)
    } else {
        sizes(ex, batched, &t, batch, supplied_size)
    };
    let need_x = status == rocblas_status_success && sizes[0] > 0 && w_x == 0;
    let need_inv = status == rocblas_status_success && sizes[2] > 0 && w_inv == 0;
    let mem = h.malloc(&[if need_x { sizes[0] } else { 0 }, if need_inv { sizes[2] } else { 0 }]);
    if !mem.success {
        return rocblas_status_memory_error;
    }
    let w = Work {
        optimal: optimal || need_x,
        x: if need_x { mem.pointers[0] } else { w_x },
        inv: if need_inv { mem.pointers[1] } else { w_inv },
        inv_off: supplied.off,
    };
    let supplied = (supplied.p != 0).then_some(supplied);
    if wide {
        launcher_64(h, ex, batched, t, alpha, a, b, batch, w, supplied, supplied_size)
    } else {
        launcher(h, ex, batched, t, alpha, a, b, batch, w, supplied, supplied_size)
    }
}

/// rocBLAS's internal trtri templates: [`trtri`], its temporary borrowed from the handle when the caller gives
/// none and rocBLAS's size asks for it.
pub fn internal_trtri(
    h: &mut Handle,
    ex: i32,
    upper: bool,
    unit: bool,
    n: i64,
    a: Op,
    sub_a: i64,
    inv: Op,
    sub_inv: i64,
    batch: i64,
    sub_batch: i64,
    c: Op,
) -> rocblas_status {
    if n <= 0 || batch <= 0 || sub_batch <= 0 {
        return rocblas_status_success;
    }
    let els = trtri_temp_elements(n, 1) as i64;
    if c.p == 0 && els > 0 {
        let mem = h.malloc(&[(els * esize(ex)) as usize]);
        if !mem.success {
            return rocblas_status_memory_error;
        }
        let c = Op { p: mem.pointers[0], off: 0, ld: 0, stride: 0, array: 0, ty: ex };
        return trtri(h, ex, upper, unit, n, a, sub_a, inv, sub_inv, batch, sub_batch, c);
    }
    let c = if c.array != 0 { c } else { Op { stride: 0, ..c } };
    trtri(h, ex, upper, unit, n, a, sub_a, inv, sub_inv, batch, sub_batch, c)
}

// ---- the API ----

fn valid(side: rocblas_side, uplo: rocblas_fill, trans: rocblas_operation, diag: rocblas_diagonal) -> bool {
    matches!(side, rocblas_side_left | rocblas_side_right)
        && matches!(uplo, rocblas_fill_lower | rocblas_fill_upper)
        && matches!(trans, rocblas_operation_none | rocblas_operation_transpose | rocblas_operation_conjugate_transpose)
        && matches!(diag, rocblas_diagonal_non_unit | rocblas_diagonal_unit)
}

fn op_code(trans: rocblas_operation) -> i32 {
    match trans {
        rocblas_operation_none => 0,
        rocblas_operation_transpose => 1,
        _ => 2,
    }
}

/// Prints rocBLAS's warning once.
fn warn(once: &std::sync::Once, text: &str) {
    once.call_once(|| eprintln!("{text}"));
}

/// rocblas_trsm_ex_impl and its batched and strided forms (`rocblas_{s,d,c,z}trsm*` are these without inverse
/// blocks): rocBLAS's argument checks in its order, B zeroed for a host alpha of zero, rocBLAS's workspace (its size
/// for a size query; the backup's, `rocblas_status_perf_degraded`, when the handle lacks the optimal), then the
/// launcher. `a` and `b` carry their leading dimensions and batch strides; `supplied` (null for none) the caller's
/// inverse blocks, an array of pointers when `batched`.
unsafe fn trsm_api(
    handle: rocblas_handle,
    ex: i32,
    batched: bool,
    wide: bool,
    side: rocblas_side,
    uplo: rocblas_fill,
    trans: rocblas_operation,
    diag: rocblas_diagonal,
    m: i64,
    n: i64,
    alpha: *const c_void,
    a: Op,
    b: Op,
    batch: i64,
    supplied: *const c_void,
    supplied_size: i64,
    stride_inv: i64,
) -> rocblas_status {
    static SMALL_INV: std::sync::Once = std::sync::Once::new();
    static DEGRADED: std::sync::Once = std::sync::Once::new();
    // SAFETY: the caller's handle and arguments.
    unsafe {
        Handle::with(handle, |h| {
            // rocblas_trsm_arg_check.
            if !valid(side, uplo, trans, diag) {
                return rocblas_status_invalid_value;
            }
            let left = side == rocblas_side_left;
            let k = if left { m } else { n };
            if batch < 0 || m < 0 || n < 0 || a.ld < k || b.ld < m {
                return rocblas_status_invalid_size;
            }
            if m == 0 || n == 0 || batch == 0 {
                return if h.query { rocblas_status_size_unchanged } else { rocblas_status_success };
            }
            let alpha_sc = Sc::of(h, alpha, 0, ex);
            if !h.query && (b.p == 0 || alpha.is_null() || (h.pointer_mode == 0 && !alpha_sc.is_zero() && a.p == 0)) {
                return rocblas_status_invalid_pointer;
            }
            // rocBLAS zeroes B here in a size query too (B need not be there); not in one here.
            if !h.query && h.pointer_mode == 0 && alpha_sc.is_zero() {
                return h.timed(|h| zero(h, ex, m, n, b, batch));
            }
            let t = Tri {
                left,
                upper: uplo == rocblas_fill_upper,
                trans: op_code(trans),
                unit: diag == rocblas_diagonal_unit,
                m,
                n,
            };
            // rocblas_internal_trsm_template_mem(_64).
            let (status, sizes) = if wide {
                sizes_64(ex, batched, &t, a.ld, b.ld, batch, supplied_size)
            } else {
                sizes(ex, batched, &t, batch, supplied_size)
            };
            if status != rocblas_status_success && status != rocblas_status_continue {
                return status;
            }
            if h.query {
                return if status == rocblas_status_continue {
                    rocblas_status_size_unchanged
                } else {
                    h.set_optimal(&sizes[..4])
                };
            }
            if !supplied.is_null() && supplied_size / BLOCK < k {
                warn(
                    &SMALL_INV,
                    "WARNING: TRSM invA_size argument is too small; invA argument is being ignored; TRSM performance \
                     is degraded",
                );
            }
            h.timed(|h| {
                let mut perf = rocblas_status_success;
                let mut mem = None;
                if status == rocblas_status_success {
                    let first = h.malloc(&sizes[..4]);
                    if first.success {
                        mem = Some(first);
                    } else if wide {
                        return rocblas_status_memory_error;
                    } else {
                        drop(first);
                        // rocBLAS's backup X (128 elements a batch) is also trtri's temporary C when it inverts
                        // the blocks, which needs (k / 128) 64 x 64 blocks: rocBLAS writes past it; here it has them.
                        let c_temp = if supplied_size / BLOCK < k { (k / BLOCK * (BLOCK / 2).pow(2)) as usize } else { 0 };
                        let x = sizes[4].max(c_temp * esize(ex) as usize);
                        let backup = h.malloc(&[x, sizes[1], sizes[2], sizes[3]]);
                        if !backup.success {
                            return rocblas_status_memory_error;
                        }
                        warn(&DEGRADED, "WARNING: Device memory allocation size is too small for TRSM; TRSM performance is degraded");
                        perf = rocblas_status_perf_degraded;
                        mem = Some(backup);
                    }
                }
                let (x, inv) = mem.as_ref().map_or((0, 0), |m| (m.pointers[0], m.pointers[2]));
                let w = Work { optimal: perf == rocblas_status_success, x, inv, inv_off: 0 };
                let sup = (!supplied.is_null()).then(|| {
                    if batched {
                        Op::array(supplied, 0, BLOCK, ex)
                    } else {
                        Op::strided(supplied, 0, BLOCK, stride_inv, ex)
                    }
                });
                let s = if wide {
                    launcher_64(h, ex, batched, t, alpha_sc, a, b, batch, w, sup, supplied_size)
                } else {
                    launcher(h, ex, batched, t, alpha_sc, a, b, batch, w, sup, supplied_size)
                };
                if s != rocblas_status_success { s } else { perf }
            })
        })
    }
}

/// The type of compute type `t` of trsm_ex (single, double and their complex types).
fn compute(t: rocblas_datatype) -> Option<i32> {
    Some(match t {
        rocblas_datatype_f32_r => ty::S,
        rocblas_datatype_f64_r => ty::D,
        rocblas_datatype_f32_c => ty::C,
        rocblas_datatype_f64_c => ty::Z,
        _ => return None,
    })
}

pub unsafe fn rocblas_trsm_ex(
    handle: rocblas_handle,
    side: rocblas_side,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    diag: rocblas_diagonal,
    m: rocblas_int,
    n: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    lda: rocblas_int,
    B: *mut c_void,
    ldb: rocblas_int,
    invA: *const c_void,
    invA_size: rocblas_int,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    let Some(ex) = compute(compute_type) else { return rocblas_status_not_implemented };
    let (lda, ldb) = (i64::from(lda), i64::from(ldb));
    let (a, b) = (Op::strided(A, 0, lda, 0, ex), Op::strided(B, 0, ldb, 0, ex));
    // SAFETY: the caller's arguments, of the compute type.
    unsafe {
        trsm_api(
            handle,
            ex,
            false,
            false,
            side,
            uplo,
            transA,
            diag,
            m.into(),
            n.into(),
            alpha,
            a,
            b,
            1,
            invA,
            invA_size.into(),
            0,
        )
    }
}

pub unsafe fn rocblas_trsm_batched_ex(
    handle: rocblas_handle,
    side: rocblas_side,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    diag: rocblas_diagonal,
    m: rocblas_int,
    n: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    lda: rocblas_int,
    B: *mut c_void,
    ldb: rocblas_int,
    batch_count: rocblas_int,
    invA: *const c_void,
    invA_size: rocblas_int,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    let Some(ex) = compute(compute_type) else { return rocblas_status_not_implemented };
    let (a, b) = (Op::array(A, 0, lda.into(), ex), Op::array(B, 0, ldb.into(), ex));
    // SAFETY: the caller's arguments, arrays of pointers to the compute type.
    unsafe {
        trsm_api(
            handle,
            ex,
            true,
            false,
            side,
            uplo,
            transA,
            diag,
            m.into(),
            n.into(),
            alpha,
            a,
            b,
            batch_count.into(),
            invA,
            invA_size.into(),
            0,
        )
    }
}

pub unsafe fn rocblas_trsm_strided_batched_ex(
    handle: rocblas_handle,
    side: rocblas_side,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    diag: rocblas_diagonal,
    m: rocblas_int,
    n: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    lda: rocblas_int,
    stride_A: rocblas_stride,
    B: *mut c_void,
    ldb: rocblas_int,
    stride_B: rocblas_stride,
    batch_count: rocblas_int,
    invA: *const c_void,
    invA_size: rocblas_int,
    stride_invA: rocblas_stride,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    let Some(ex) = compute(compute_type) else { return rocblas_status_not_implemented };
    let (a, b) = (Op::strided(A, 0, lda.into(), stride_A, ex), Op::strided(B, 0, ldb.into(), stride_B, ex));
    // SAFETY: the caller's arguments, of the compute type.
    unsafe {
        trsm_api(
            handle,
            ex,
            false,
            false,
            side,
            uplo,
            transA,
            diag,
            m.into(),
            n.into(),
            alpha,
            a,
            b,
            batch_count.into(),
            invA,
            invA_size.into(),
            stride_invA,
        )
    }
}

/// The typed trsm functions: plain, `_batched` (arrays of pointers) and `_strided_batched`, of 32- and 64-bit
/// integers.
macro_rules! typed_trsm {
    ($($T:ty, $ex:expr, $plain:ident, $plain64:ident, $batched:ident, $batched64:ident, $strided:ident, $strided64:ident;)*) => {$(
        typed_trsm!(@plain $plain, $T, $ex, rocblas_int, false);
        typed_trsm!(@plain $plain64, $T, $ex, i64, true);
        typed_trsm!(@batched $batched, $T, $ex, rocblas_int, false);
        typed_trsm!(@batched $batched64, $T, $ex, i64, true);
        typed_trsm!(@strided $strided, $T, $ex, rocblas_int, false);
        typed_trsm!(@strided $strided64, $T, $ex, i64, true);
    )*};
    (@plain $name:ident, $T:ty, $ex:expr, $int:ty, $wide:expr) => {
        pub unsafe fn $name(
            handle: rocblas_handle, side: rocblas_side, uplo: rocblas_fill, transA: rocblas_operation,
            diag: rocblas_diagonal, m: $int, n: $int, alpha: *const $T, A: *const $T, lda: $int, B: *mut $T, ldb: $int,
        ) -> rocblas_status {
            let (a, b) = (Op::strided(A.cast(), 0, lda.into(), 0, $ex), Op::strided(B.cast(), 0, ldb.into(), 0, $ex));
            // SAFETY: the caller's arguments.
            unsafe {
                trsm_api(handle, $ex, false, $wide, side, uplo, transA, diag, m.into(), n.into(), alpha.cast(), a, b, 1,
                    std::ptr::null(), 0, 0)
            }
        }
    };
    (@batched $name:ident, $T:ty, $ex:expr, $int:ty, $wide:expr) => {
        pub unsafe fn $name(
            handle: rocblas_handle, side: rocblas_side, uplo: rocblas_fill, transA: rocblas_operation,
            diag: rocblas_diagonal, m: $int, n: $int, alpha: *const $T, A: *const *const $T, lda: $int,
            B: *const *mut $T, ldb: $int, batch_count: $int,
        ) -> rocblas_status {
            let (a, b) = (Op::array(A.cast(), 0, lda.into(), $ex), Op::array(B.cast(), 0, ldb.into(), $ex));
            // SAFETY: the caller's arguments.
            unsafe {
                trsm_api(handle, $ex, true, $wide, side, uplo, transA, diag, m.into(), n.into(), alpha.cast(), a, b,
                    batch_count.into(), std::ptr::null(), 0, 0)
            }
        }
    };
    (@strided $name:ident, $T:ty, $ex:expr, $int:ty, $wide:expr) => {
        pub unsafe fn $name(
            handle: rocblas_handle, side: rocblas_side, uplo: rocblas_fill, transA: rocblas_operation,
            diag: rocblas_diagonal, m: $int, n: $int, alpha: *const $T, A: *const $T, lda: $int,
            stride_a: rocblas_stride, B: *mut $T, ldb: $int, stride_b: rocblas_stride, batch_count: $int,
        ) -> rocblas_status {
            let a = Op::strided(A.cast(), 0, lda.into(), stride_a, $ex);
            let b = Op::strided(B.cast(), 0, ldb.into(), stride_b, $ex);
            // SAFETY: the caller's arguments.
            unsafe {
                trsm_api(handle, $ex, false, $wide, side, uplo, transA, diag, m.into(), n.into(), alpha.cast(), a, b,
                    batch_count.into(), std::ptr::null(), 0, 0)
            }
        }
    };
}

typed_trsm! {
    f32, ty::S, rocblas_strsm, rocblas_strsm_64, rocblas_strsm_batched, rocblas_strsm_batched_64,
        rocblas_strsm_strided_batched, rocblas_strsm_strided_batched_64;
    f64, ty::D, rocblas_dtrsm, rocblas_dtrsm_64, rocblas_dtrsm_batched, rocblas_dtrsm_batched_64,
        rocblas_dtrsm_strided_batched, rocblas_dtrsm_strided_batched_64;
    rocblas_float_complex, ty::C, rocblas_ctrsm, rocblas_ctrsm_64, rocblas_ctrsm_batched, rocblas_ctrsm_batched_64,
        rocblas_ctrsm_strided_batched, rocblas_ctrsm_strided_batched_64;
    rocblas_double_complex, ty::Z, rocblas_ztrsm, rocblas_ztrsm_64, rocblas_ztrsm_batched, rocblas_ztrsm_batched_64,
        rocblas_ztrsm_strided_batched, rocblas_ztrsm_strided_batched_64;
}

/// How trtri is called: one matrix, arrays of pointers, strided batches.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    One,
    Batched,
    Strided,
}

/// rocblas_trtri_impl and its batched forms: the temporary's size for a size query, rocBLAS's argument checks, the
/// temporary borrowed, then [`trtri`].
unsafe fn trtri_api(
    handle: rocblas_handle,
    ex: i32,
    form: Form,
    uplo: rocblas_fill,
    diag: rocblas_diagonal,
    n: i64,
    a: Op,
    inv: Op,
    batch: i64,
) -> rocblas_status {
    let es = esize(ex) as usize;
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            let els = trtri_temp_elements(n, 1);
            let sizes = match form {
                Form::One => vec![els * es],
                Form::Batched => vec![els * batch.max(0) as usize * es, batch.max(0) as usize * 8],
                Form::Strided => vec![trtri_temp_elements(n, batch) * es],
            };
            if h.query {
                return if n == 0 || (form != Form::One && batch == 0) {
                    rocblas_status_size_unchanged
                } else {
                    h.set_optimal(&sizes)
                };
            }
            // rocblas_trtri_arg_check.
            if !matches!(uplo, rocblas_fill_lower | rocblas_fill_upper)
                || !matches!(diag, rocblas_diagonal_non_unit | rocblas_diagonal_unit)
            {
                return rocblas_status_invalid_value;
            }
            if batch < 0 || n < 0 || a.ld < n || inv.ld < n {
                return rocblas_status_invalid_size;
            }
            if n == 0 || batch == 0 {
                return rocblas_status_success;
            }
            if a.p == 0 || inv.p == 0 {
                return rocblas_status_invalid_pointer;
            }
            h.timed(|h| {
                let mem = h.malloc(&sizes);
                if !mem.success {
                    return rocblas_status_memory_error;
                }
                // The batched form's temporaries are one a batch (rocBLAS's array of pointers to them); the others
                // one for all.
                let stride = if form == Form::Batched { els as i64 } else { 0 };
                let c = Op { p: mem.pointers[0], off: 0, ld: 0, stride, array: 0, ty: ex };
                trtri(h, ex, uplo == rocblas_fill_upper, diag == rocblas_diagonal_unit, n, a, 0, inv, 0, batch, 1, c)
            })
        })
    }
}

/// The typed trtri functions: plain, `_batched` and `_strided_batched`.
macro_rules! typed_trtri {
    ($($T:ty, $ex:expr, $plain:ident, $batched:ident, $strided:ident;)*) => {$(
        pub unsafe fn $plain(
            handle: rocblas_handle, uplo: rocblas_fill, diag: rocblas_diagonal, n: rocblas_int, A: *const $T,
            lda: rocblas_int, invA: *mut $T, ldinvA: rocblas_int,
        ) -> rocblas_status {
            let (lda, ldinvA, n64) = (i64::from(lda), i64::from(ldinvA), i64::from(n));
            let a = Op::strided(A.cast(), 0, lda, lda * n64, $ex);
            let inv = Op::strided(invA.cast_const().cast(), 0, ldinvA, ldinvA * n64, $ex);
            // SAFETY: the caller's arguments.
            unsafe { trtri_api(handle, $ex, Form::One, uplo, diag, n64, a, inv, 1) }
        }
        pub unsafe fn $batched(
            handle: rocblas_handle, uplo: rocblas_fill, diag: rocblas_diagonal, n: rocblas_int, A: *const *const $T,
            lda: rocblas_int, invA: *const *mut $T, ldinvA: rocblas_int, batch_count: rocblas_int,
        ) -> rocblas_status {
            let a = Op::array(A.cast(), 0, lda.into(), $ex);
            let inv = Op::array(invA.cast(), 0, ldinvA.into(), $ex);
            // SAFETY: the caller's arguments.
            unsafe { trtri_api(handle, $ex, Form::Batched, uplo, diag, n.into(), a, inv, batch_count.into()) }
        }
        pub unsafe fn $strided(
            handle: rocblas_handle, uplo: rocblas_fill, diag: rocblas_diagonal, n: rocblas_int, A: *const $T,
            lda: rocblas_int, stride_a: rocblas_stride, invA: *mut $T, ldinvA: rocblas_int,
            stride_invA: rocblas_stride, batch_count: rocblas_int,
        ) -> rocblas_status {
            let a = Op::strided(A.cast(), 0, lda.into(), stride_a, $ex);
            let inv = Op::strided(invA.cast_const().cast(), 0, ldinvA.into(), stride_invA, $ex);
            // SAFETY: the caller's arguments.
            unsafe { trtri_api(handle, $ex, Form::Strided, uplo, diag, n.into(), a, inv, batch_count.into()) }
        }
    )*};
}

typed_trtri! {
    f32, ty::S, rocblas_strtri, rocblas_strtri_batched, rocblas_strtri_strided_batched;
    f64, ty::D, rocblas_dtrtri, rocblas_dtrtri_batched, rocblas_dtrtri_strided_batched;
    rocblas_float_complex, ty::C, rocblas_ctrtri, rocblas_ctrtri_batched, rocblas_ctrtri_strided_batched;
    rocblas_double_complex, ty::Z, rocblas_ztrtri, rocblas_ztrtri_batched, rocblas_ztrtri_strided_batched;
}
