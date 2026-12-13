//! SpMM, `rocsparse_spmm`, as rocSPARSE 7.2.4 computes it: rocsparse_spmm.cpp's checks and format dispatch, then
//! csrmm (row split, merge path, nnz split; cscmm through it), coomm (atomic, segmented, segmented atomic), bsrmm
//! and bellmm with their buffer sizes, analyses (the preprocess stage) and kernel selections, on `cu/spmm.cu`.
//!
//! Paths below are rocSPARSE's `library/src`. The compute stage launches kernels only: no allocation and no wait
//! for the stream (in host pointer mode the scalars are read on the host, as rocSPARSE reads them).

use crate::core::*;
use crate::descr::*;
use crate::generic::{Sc, dsize, valid_dt, valid_op};
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_spmm_alg_::*;
use zlocm_rocsparse_sys::rocsparse_spmm_stage_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    spmm => [rocsparse_spmm],
);

/// `Mm` of `cu/spmm.cu`: what every kernel reads.
#[repr(C)]
#[derive(Clone, Copy)]
struct Mm {
    m: i64,
    n: i64,
    k: i64,
    nnz: i64,
    ptr: *const c_void,
    ind: *const c_void,
    val: *const c_void,
    it: i64,
    jt: i64,
    at: i64,
    base: i64,
    sa: i64,
    sv: i64,
    b: *const c_void,
    bt: i64,
    ldb: i64,
    sb: i64,
    c: *mut c_void,
    ldc: i64,
    sc: i64,
    colc: i64,
    ca: i64,
    cb: i64,
    alpha: Sc,
    beta: Sc,
    bd: i64,
    dirrow: i64,
    ell: i64,
    tb: i64,
    ob_col: i64,
    buf: *mut c_void,
}

/// rocsparse_csrmm_alg.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CsrAlg {
    RowSplit,
    NnzSplit,
    MergePath,
}

/// rocsparse_coomm_alg.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CooAlg {
    Atomic,
    Segmented,
    SegmentedAtomic,
}

const NONE: rocsparse_operation = rocsparse_operation_none;
const CT: rocsparse_operation = rocsparse_operation_conjugate_transpose;
const I32: rocsparse_indextype = rocsparse_indextype_i32;
const I64: rocsparse_indextype = rocsparse_indextype_i64;

/// The data types of csrmm's, coomm's and bsrmm's instantiations (T, A): rocsparse_csrmm.cpp,
/// rocsparse_coomm.cpp, rocsparse_bsrmm.cpp (B is A's type, C is T).
fn values_ok(t: rocsparse_datatype, a: rocsparse_datatype) -> bool {
    matches!(
        (t, a),
        (rocsparse_datatype_f32_r, rocsparse_datatype_f32_r)
            | (rocsparse_datatype_f64_r, rocsparse_datatype_f64_r)
            | (rocsparse_datatype_f32_c, rocsparse_datatype_f32_c)
            | (rocsparse_datatype_f64_c, rocsparse_datatype_f64_c)
            | (rocsparse_datatype_i32_r, rocsparse_datatype_i8_r)
            | (rocsparse_datatype_f32_r, rocsparse_datatype_i8_r)
            | (rocsparse_datatype_f32_r, rocsparse_datatype_f16_r)
            | (rocsparse_datatype_f32_r, rocsparse_datatype_bf16_r)
    )
}

/// A's data types of the analyses' instantiations (rocsparse_csrmm_analysis.cpp, rocsparse_coomm_analysis.cpp).
fn a_ok(a: rocsparse_datatype) -> bool {
    [rocsparse_datatype_f32_r, rocsparse_datatype_f64_r, rocsparse_datatype_f32_c, rocsparse_datatype_f64_c]
        .into_iter()
        .chain([rocsparse_datatype_i8_r, rocsparse_datatype_f16_r, rocsparse_datatype_bf16_r])
        .any(|x| x == a)
}

/// csrmm's and bsrmm's index types (I, J).
fn csr_index_ok(i: rocsparse_indextype, j: rocsparse_indextype) -> bool {
    matches!((i, j), (I32, I32) | (I64, I32) | (I64, I64))
}

/// coomm's and bellmm's index type.
fn index_ok(i: rocsparse_indextype) -> bool {
    matches!(i, I32 | I64)
}

fn isize(it: rocsparse_indextype) -> i64 {
    if it == I64 { 8 } else { 4 }
}

fn tsize(t: rocsparse_datatype) -> i64 {
    match t {
        rocsparse_datatype_f64_r | rocsparse_datatype_f32_c => 8,
        rocsparse_datatype_f64_c => 16,
        _ => 4,
    }
}

/// `x` rounded up to a multiple of 256 as rocSPARSE sizes buffers: ((x - 1) / 256 + 1) * 256 (x > 0).
fn up256(x: i64) -> i64 {
    ((x - 1) / 256 + 1) * 256
}

/// One SpMM computation: the handle, the compute type and the operands as the format's routine receives them.
#[derive(Clone, Copy)]
struct Op<'a> {
    h: &'a Handle,
    t: rocsparse_datatype,
    p: Mm,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    b_col: bool,
    ba: i64,
    bb: i64,
    bc: i64,
}

impl<'a> Op<'a> {
    /// A launch of `name` (of type T) over `grid` of blocks of `block`. AMD's grid takes up to 2^32 - 1 blocks in
    /// each dimension and CUDA's 65535 in y and z, so a larger one runs in parts of at most `PART` along y and z,
    /// each kernel told its part's offsets (`Off` of cu/spmm.cu).
    fn go(&self, name: &str, grid: (i64, i64, i64), block: (u32, u32, u32), args: &[*const c_void]) -> Result {
        const PART: i64 = 65535;
        let g = |x: i64| u32::try_from(x).map_err(|_| INVALID_SIZE);
        let (x, y, z) = (g(grid.0)?, g(grid.1)? as i64, g(grid.2)? as i64);
        let name = crate::rsp::kernel(name, self.t)?;
        for z0 in (0..z).step_by(PART as usize) {
            for y0 in (0..y).step_by(PART as usize) {
                let (ny, nz) = ((y - y0).min(PART) as u32, (z - z0).min(PART) as u32);
                let shape = Shape { grid: (x, ny, nz), block, shared: 0 };
                let off = [y0, z0];
                let mut all = args.to_vec();
                all.push((&raw const off).cast());
                // SAFETY: the kernels read the operands the descriptors describe and the caller's buffer as
                // rocSPARSE sizes it.
                unsafe { self.h.launch_shape(&kernels::spmm, &name, shape, &all) }?;
            }
        }
        Ok(())
    }

    /// The scalars on the host: Some in host pointer mode.
    fn host(&self, s: &Sc) -> Result<Option<[f64; 2]>> {
        if self.h.device_scalars() { Ok(None) } else { s.host(self.h).map(Some) }
    }

    /// Host pointer mode with alpha 0 and beta 1 (csrmm_quickreturn, coomm_quickreturn).
    fn nothing(&self) -> Result<bool> {
        Ok(self.host(&self.p.alpha)? == Some([0.0, 0.0]) && self.host(&self.p.beta)? == Some([1.0, 0.0]))
    }

    /// The nn kernels' case: B by columns and not transposed, or by rows and transposed (else nt).
    fn nn(&self) -> bool {
        (self.b_col && self.trans_b == NONE) || (!self.b_col && self.trans_b != NONE)
    }

    /// rocsparse::scale_2d_array (rocsparse_common.cpp): C = beta C over m x n, batch_count batches.
    fn scale(&self, m: i64, n: i64, batch_count: i64, stride: i64) -> Result {
        if self.host(&self.p.beta)? == Some([1.0, 0.0]) {
            return Ok(());
        }
        let (ld, s, c, colc) = (self.p.ldc, self.p.beta, self.p.c, self.p.colc);
        self.go("scale2d", ((m * n - 1) / 256 + 1, batch_count, 1), (256, 1, 1), &args![m, n, ld, stride, s, c, colc])
    }

    /// Batch `q` as a computation of one batch: A's offsets, indices and values (`per` values to an index), B and
    /// C moved by their batch strides, as the row split kernels index batch q.
    fn batch(&self, q: i64, per: i64) -> Result<Op<'a>> {
        let p = &self.p;
        let at = |x: *const c_void, stride: i64, size: i64| {
            x.cast::<u8>().wrapping_offset((stride * size * q) as isize).cast::<c_void>()
        };
        let mut one = *self;
        let it = |t: i64| isize(t as rocsparse_indextype);
        let dt = |t: i64| dsize(t as rocsparse_datatype).map(|x| x as i64);
        one.p.ptr = at(p.ptr, p.sa, it(p.it));
        one.p.ind = at(p.ind, p.sv, it(p.jt));
        one.p.val = at(p.val, p.sv * per, dt(p.at)?);
        one.p.b = at(p.b, p.sb, dt(p.bt)?);
        one.p.c = at(p.c, p.sc, tsize(self.t)).cast_mut();
        (one.p.sa, one.p.sv, one.p.sb, one.p.sc) = (0, 0, 0, 0);
        (one.ba, one.bb, one.bc) = (1, 1, 1);
        Ok(one)
    }

    /// `f` on every batch of C, each as a computation of one batch (`batch`). The analysis of `alg` (merge path's
    /// coordinates, nnz split's row limits) depends on A's offsets: when A's batches have offsets of their own it
    /// is redone for each batch, batch 0 last, so that the buffer holds batch 0's analysis after the call as
    /// before it.
    fn each_batch(&self, alg: Option<CsrAlg>, per: i64, f: impl Fn(&Op) -> Result) -> Result {
        if self.bc == 1 {
            return f(self);
        }
        for q in (1..self.bc).chain([0]) {
            let one = self.batch(q, per)?;
            if let Some(alg) = alg.filter(|_| self.p.sa != 0) {
                one.csrmm_analysis(alg)?;
            }
            f(&one)?;
        }
        Ok(())
    }

    // ---- csrmm (rocsparse_csrmm_impl.cpp and its templates) ----

    /// csrmm_template: quickreturn, the batch check of csrmm_core, then csrmm_template_dispatch.
    fn csrmm(&self, alg: CsrAlg) -> Result {
        let (m, n, k) = (self.p.m, self.p.n, self.p.k);
        if m == 0 || n == 0 || k == 0 {
            let rows = if self.trans_a == NONE { m } else { k };
            if rows * n > 0 {
                ensure!(!self.p.c.is_null(), INVALID_POINTER);
                self.scale(rows, n, self.bc, self.p.sc)?;
            }
            return Ok(());
        }
        if self.nothing()? {
            return Ok(());
        }
        let (ba, bb, bc) = (self.ba, self.bb, self.bc);
        ensure!((ba == 1 && bb == bc) || (bb == 1 && ba == bc) || (ba == bc && ba == bb), INVALID_VALUE);
        self.csrmm_dispatch(alg)
    }

    /// csrmm_template_dispatch: nnz split and merge path compute A x B only, A^T B going by row split.
    fn csrmm_dispatch(&self, alg: CsrAlg) -> Result {
        match alg {
            CsrAlg::NnzSplit if self.trans_a == NONE => self.nnz_split(),
            CsrAlg::MergePath if self.trans_a == NONE => self.merge(),
            _ => self.row_split(),
        }
    }

    /// The buffer of csrmm_buffer_size_core.
    fn csrmm_buffer(&self, alg: CsrAlg) -> i64 {
        let (m, n, k, nnz) = (self.p.m, self.p.n, self.p.k, self.p.nnz);
        if m == 0 || n == 0 || k == 0 || self.trans_a != NONE {
            return 0;
        }
        let j = isize(self.p.jt as rocsparse_indextype);
        match alg {
            CsrAlg::RowSplit => 0,
            CsrAlg::NnzSplit => {
                let nblocks = (nnz - 1) / 256 + 1;
                j * up256(nblocks + 1) + j * up256(nblocks) + tsize(self.t) * up256(nblocks * n)
            }
            CsrAlg::MergePath => 2 * 8 * up256((m + nnz - 1) / 256 + 1),
        }
    }

    /// csrmm_analysis_core: nnz split's row limits, merge path's coordinates.
    fn csrmm_analysis(&self, alg: CsrAlg) -> Result {
        let (m, n, k, nnz) = (self.p.m, self.p.n, self.p.k, self.p.nnz);
        if m == 0 || n == 0 || k == 0 || self.trans_a != NONE || alg == CsrAlg::RowSplit {
            return Ok(());
        }
        ensure!(!self.p.buf.is_null(), INVALID_POINTER);
        let p = self.p;
        let shape = |count: i64| Shape { grid: (((count - 1) / 256 + 1) as u32, 1, 1), block: (256, 1, 1), shared: 0 };
        if alg == CsrAlg::NnzSplit {
            let nblocks = (nnz - 1) / 256 + 1;
            let limits = p.buf;
            // SAFETY: the buffer csrmm_buffer sized.
            return unsafe {
                self.h.launch_shape(&kernels::spmm, "nnz_limits", shape(nblocks), &args![p, limits, nblocks])
            };
        }
        let count = (m + nnz - 1) / 256 + 1;
        let (c0, c1) = self.coords(count);
        // SAFETY: as above.
        unsafe { self.h.launch_shape(&kernels::spmm, "merge_coords", shape(count), &args![p, c0, c1, count]) }
    }

    /// Merge path's coordinates in the buffer.
    fn coords(&self, count: i64) -> (*mut c_void, *mut c_void) {
        let c0 = self.p.buf;
        (c0, c0.cast::<u8>().wrapping_add(8 * up256(count) as usize).cast())
    }

    /// csrmm_template_row_split (rocsparse_csrmm_template_row_split.cpp).
    fn row_split(&self) -> Result {
        let (m, n, k, bc) = (self.p.m, self.p.n, self.p.k, self.bc);
        let p = self.p;
        let nn = self.nn();
        if self.trans_a != NONE {
            self.scale(k, n, bc, p.sc)?;
            let bt = (!nn) as i32;
            return self.go("rs_t", ((m - 1) / 64 + 1, (n - 1) / 4 + 1, bc), (256, 1, 1), &args![p, bt]);
        }
        if nn {
            if n <= 32 {
                return self.go("rs_nn_shared", ((m - 1) / 32 + 1, (n - 1) / 8 + 1, bc), (256, 1, 1), &args![p]);
            }
            let end = n - n % 8;
            let (zero, eight, one) = (0i64, 8i32, 1i32);
            self.go("rs_nn", ((m - 1) / 32 + 1, (end - 1) / 8 + 1, bc), (256, 1, 1), &args![p, zero, eight])?;
            if end < n {
                self.go("rs_nn", ((m - 1) / 32 + 1, n - end, bc), (256, 1, 1), &args![p, end, one])?;
            }
            return Ok(());
        }
        let (mut start, mut end) = (0i64, n);
        while end - start >= 16 {
            let cols = end - start;
            let (l, e) = if cols >= 64 {
                end = start + cols - cols % 64;
                (8i32, 0i32)
            } else {
                ((cols / 8) as i32, (cols % 8) as i32)
            };
            self.go("rs_nt", ((m - 1) / 16 + 1, bc, 1), (256, 1, 1), &args![p, start, end, l, e])?;
            start = end;
            end = n;
        }
        if end - start > 0 {
            let w: i32 = if end - start <= 8 { 8 } else { 16 };
            let grid = ((m - 1) / (256 / w as i64) + 1, bc, 1);
            self.go("rs_nt_rem", grid, (256, 1, 1), &args![p, start, end, w])?;
        }
        Ok(())
    }

    /// csrmm_template_merge (rocsparse_csrmm_template_merge.cpp) on every batch.
    fn merge(&self) -> Result {
        ensure!(!self.p.buf.is_null(), INVALID_POINTER);
        self.each_batch(Some(CsrAlg::MergePath), 1, |one| one.merge_one())
    }

    /// csrmm_template_merge on one batch.
    fn merge_one(&self) -> Result {
        let (m, n, nnz) = (self.p.m, self.p.n, self.p.nnz);
        self.scale(m, n, 1, 0)?;
        let count = (m + nnz - 1) / 256 + 1;
        let (c0, c1) = self.coords(count);
        let p = self.p;
        let run = |nt: i32, w: i32, bs: u32, off: i64, lim: i64| {
            let grid = ((count - 1) / (bs as i64 / w as i64) + 1, 1, 1);
            self.go("merge", grid, (bs, 1, 1), &args![p, c0, c1, nt, w, bs as i32, off, lim])
        };
        if self.nn() {
            let w = [16i32, 32, 64].into_iter().find(|&w| n <= w as i64).unwrap_or(256);
            return run(0, w, 256, 0, n);
        }
        let main_w = [256i64, 128, 64].into_iter().find(|&w| n >= w);
        let main = main_w.map_or(0, |w| n - n % w);
        if let Some(w) = main_w {
            run(1, w as i32, w as u32, 0, main)?;
        }
        let rem = n - main;
        if rem > 0 {
            let w = [8i32, 16, 32, 64, 128].into_iter().find(|&w| rem <= w as i64).unwrap_or(256);
            run(1, w, 256, main, n)?;
        }
        Ok(())
    }

    /// csrmm_template_nnz_split (rocsparse_csrmm_template_nnz_split.cpp) on every batch.
    fn nnz_split(&self) -> Result {
        ensure!(!self.p.buf.is_null(), INVALID_POINTER);
        self.each_batch(Some(CsrAlg::NnzSplit), 1, |one| one.nnz_split_one())
    }

    /// csrmm_template_nnz_split on one batch.
    fn nnz_split_one(&self) -> Result {
        let (m, n, nnz) = (self.p.m, self.p.n, self.p.nnz);
        self.scale(m, n, 1, 0)?;
        let p = self.p;
        let nblocks = (nnz - 1) / 256 + 1;
        let j = isize(p.jt as rocsparse_indextype);
        let limits = p.buf;
        let rbr = limits.cast::<u8>().wrapping_add((j * up256(nblocks + 1)) as usize).cast::<c_void>();
        let vbr = rbr.cast::<u8>().wrapping_add((j * up256(nblocks)) as usize).cast::<c_void>();
        if self.nn() {
            let w = [8i64, 4, 2, 1].into_iter().find(|&w| n >= w).unwrap_or(1);
            let main = n - n % w;
            let (zero, one) = (0i32, 1i32);
            if main > 0 {
                let wi = w as i32;
                self.go("nnz_nn", (nblocks, 1, 1), (256, 1, 1), &args![p, limits, rbr, vbr, main, wi, zero])?;
            }
            let rem = n - main;
            if rem > 0 {
                let wr = [1i32, 2, 4, 8].into_iter().find(|&w| rem <= w as i64).unwrap_or(8);
                self.go("nnz_nn", (nblocks, 1, 1), (256, 1, 1), &args![p, limits, rbr, vbr, main, wr, one])?;
            }
            return self.go("nnz_reduce", (n, 1, 1), (1024, 1, 1), &args![p, rbr, vbr, nblocks]);
        }
        self.seg_atomic(limits, false, false)
    }

    /// csrmmnt_nnz_split_dispatch and coommnn_atomic_dispatch (wavefront 64): the main kernel over the columns
    /// below a multiple of 64 (up to 256 at a time), the remainder kernel over the rest.
    fn seg_atomic(&self, limits: *mut c_void, coo: bool, transb: bool) -> Result {
        let p = self.p;
        let (n, nnz) = (p.n, p.nnz);
        let grid = ((nnz - 1) / 256 + 1, if coo { self.bc } else { 1 }, 1);
        let loops = [4i64, 3, 2, 1].into_iter().find(|&l| n >= 64 * l);
        let main = loops.map_or(0, |l| n - n % (64 * l));
        let (coo, transb) = (coo as i32, transb as i32);
        if let Some(l) = loops {
            let (zero, w, l, rem) = (0i64, 64i32, l as i32, 0i32);
            self.go("seg_atomic", grid, (256, 1, 1), &args![p, limits, zero, main, w, l, rem, coo, transb])?;
        }
        let rest = n - main;
        if rest > 0 {
            let w = [1i32, 2, 4, 8, 16, 32].into_iter().find(|&w| rest <= w as i64).unwrap_or(64);
            let (one, rem) = (1i32, 1i32);
            self.go("seg_atomic", grid, (256, 1, 1), &args![p, limits, main, n, w, one, rem, coo, transb])?;
        }
        Ok(())
    }

    // ---- coomm (rocsparse_coomm_impl.cpp and its templates) ----

    /// coomm_template: quickreturn, the batch check, C = beta C, then the algorithm's kernels.
    fn coomm(&self, alg: CooAlg) -> Result {
        let (m, n, k) = (self.p.m, self.p.n, self.p.k);
        let rows = if self.trans_a == NONE { m } else { k };
        if m == 0 || n == 0 || k == 0 {
            if rows * n > 0 {
                // coomm_quickreturn: `dense_C == nullptr && beta == nullptr` (beta is never null here).
                self.scale(rows, n, self.bc, self.p.sc)?;
            }
            return Ok(());
        }
        if self.nothing()? {
            return Ok(());
        }
        let (ba, bb, bc) = (self.ba, self.bb, self.bc);
        ensure!((ba == 1 && bb == bc) || (bb == 1 && ba == bc) || (ba == bc && ba == bb), INVALID_VALUE);
        self.scale(rows, n, bc, self.p.sc)?;
        let transb = !self.nn();
        if self.trans_a != NONE {
            let p = self.p;
            let tb = transb as i32;
            return self.go("coo_tn", ((p.nnz - 1) / 256 + 1, n, bc), (256, 1, 1), &args![p, tb]);
        }
        match alg {
            CooAlg::Atomic => self.seg_atomic(std::ptr::null_mut(), true, transb),
            CooAlg::Segmented => self.coo_segmented(transb),
            CooAlg::SegmentedAtomic => self.coo_segmented_atomic(transb),
        }
    }

    /// The buffer of coomm_buffer_size_template_segmented.
    fn coo_buffer(&self, alg: CooAlg) -> i64 {
        let (m, n, k, nnz) = (self.p.m, self.p.n, self.p.k, self.p.nnz);
        if m == 0 || n == 0 || k == 0 || alg != CooAlg::Segmented {
            return 0;
        }
        let nblocks = (nnz - 1) / 1024 + 1;
        let i = isize(self.p.it as rocsparse_indextype);
        256 + up256(i * nblocks * self.bc) + up256(tsize(self.t) * nblocks * n * self.bc)
    }

    /// coomm_template_segmented.
    fn coo_segmented(&self, transb: bool) -> Result {
        ensure!(!self.p.buf.is_null(), INVALID_POINTER);
        let p = self.p;
        let (n, bc) = (p.n, self.bc);
        let nblocks = (p.nnz - 1) / 1024 + 1;
        let rbr = p.buf.cast::<u8>().wrapping_add(256);
        let rbr_bytes = up256(isize(p.it as rocsparse_indextype) * nblocks * bc);
        let vbr = rbr.wrapping_add(rbr_bytes as usize).cast::<c_void>();
        let rbr = rbr.cast::<c_void>();
        memset(self.h.stream, rbr, 0xFF, rbr_bytes as usize)?;
        let tb = transb as i32;
        let w = [8i64, 4, 2, 1].into_iter().find(|&w| n >= w).unwrap_or(1);
        let main = n - n % w;
        let (zero_c, zero, one) = (0i64, 0i32, 1i32);
        if main > 0 {
            let wi = w as i32;
            let grid = (nblocks, (main - 1) / w + 1, bc);
            self.go("coo_seg", grid, (256, 1, 1), &args![p, rbr, vbr, zero_c, wi, zero, tb])?;
        }
        let rem = n - main;
        if rem > 0 {
            let wr = [1i32, 2, 4, 8].into_iter().find(|&w| rem <= w as i64).unwrap_or(8);
            self.go("coo_seg", (nblocks, 1, bc), (256, 1, 1), &args![p, rbr, vbr, main, wr, one, tb])?;
        }
        self.go("coo_reduce", (n, 1, bc), (1024, 1, 1), &args![p, rbr, vbr, nblocks])
    }

    /// coomm_template_segmented_atomic (wavefront 64).
    fn coo_segmented_atomic(&self, transb: bool) -> Result {
        let p = self.p;
        let (n, bc) = (p.n, self.bc);
        let nblocks = (p.nnz - 1) / (64 * 16) + 1;
        let nt = transb as i32;
        let w = 64i32;
        let cols = [8i64, 4].into_iter().find(|&c| n >= c);
        let main = cols.map_or(0, |c| n - n % c);
        if let Some(c) = cols {
            let (zero, ci) = (0i64, c as i32);
            self.go("coo_segat", (nblocks, (main - 1) / c + 1, bc), (64, 1, 1), &args![p, zero, w, ci, nt])?;
        }
        let rem = (n - main) as i32;
        if rem > 0 {
            self.go("coo_segat", (nblocks, 1, bc), (64, 1, 1), &args![p, main, w, rem, nt])?;
        }
        Ok(())
    }

    // ---- bsrmm (rocsparse_bsrmm_impl.cpp, rocsparse_bsrmm_template_*.cpp) ----

    /// bsrmm_template: quickreturn, then blocks of 1 by csrmm_template_dispatch's row split, larger blocks by
    /// bsrmm_template_bsralg on every batch (A's values bd x bd to a block index).
    fn bsrmm(&self) -> Result {
        let (mb, n, kb, bd) = (self.p.m, self.p.n, self.p.k, self.p.bd);
        if mb == 0 || n == 0 || kb == 0 {
            if bd * mb * n > 0 {
                // bsrmm_quickreturn: `dense_C == nullptr && beta == nullptr` (beta is never null here).
                self.scale(if self.trans_a == NONE { bd * mb } else { bd * kb }, n, self.bc, self.p.sc)?;
            }
            return Ok(());
        }
        if bd == 1 {
            return self.csrmm_dispatch(CsrAlg::RowSplit);
        }
        ensure!(self.trans_a == NONE, NOT_IMPLEMENTED);
        self.each_batch(None, bd * bd, |one| one.bsralg())
    }

    /// bsrmm_template_bsralg on one batch.
    fn bsralg(&self) -> Result {
        let (mb, n, bd) = (self.p.m, self.p.n, self.p.bd);
        let p = self.p;
        let nn = self.nn() as i32;
        let m = mb * bd;
        if bd == 2 {
            if nn != 0 {
                return self.go("bsr_small_nn", ((m - 1) / 8 + 1, (n - 1) / 8 + 1, 1), (64, 1, 1), &args![p]);
            }
            let avg = (p.nnz - 1) / mb + 1;
            let w = [8i32, 16, 32].into_iter().find(|&w| avg < 2 * w as i64).unwrap_or(64);
            return self.go("bsr_small_nt", ((m - 1) / (64 / w as i64) + 1, 1, 1), (64, 1, 1), &args![p, w]);
        }
        if bd <= 32 {
            let (x, y): (u32, u32) =
                [(4, 16), (8, 8), (16, 16)].into_iter().find(|&(x, _)| bd <= x as i64).unwrap_or((32, 32));
            return self.go("bsr_large", (mb, (n - 1) / (2 * y as i64) + 1, 1), (x, y, 1), &args![p, nn]);
        }
        self.go("bsr_general", (mb, (n - 1) / 32 + 1, 1), (32, 32, 1), &args![p, nn])
    }

    // ---- bellmm (rocsparse_bellmm_impl.cpp, rocsparse_bellmm_template_general.cpp) ----

    /// bellmm_template: bellmm_checkarg, then the general kernel.
    fn bellmm(&self, a: &SpMat, b: &DnMat, c: &DnMat) -> Result {
        let p = self.p;
        let (mb, n, kb, bd) = (p.m, p.n, p.k, p.bd);
        ensure!(a.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
        ensure!(a.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
        ensure!(mb >= 0 && n >= 0 && kb >= 0 && p.ell >= 0 && bd >= 0, INVALID_SIZE);
        ensure!(bd != 0, INVALID_SIZE);
        if mb == 0 || n == 0 || kb == 0 || p.ell == 0 {
            return Ok(());
        }
        ptr!(a.col, a.val, b.values, c.values);
        ensure!(self.trans_a == NONE, NOT_IMPLEMENTED);
        if self.nn() {
            ensure!(p.ldb >= kb * bd, INVALID_SIZE);
        } else {
            ensure!(p.ldb >= n, INVALID_SIZE);
        }
        ensure!(!(p.colc != 0 && p.ldc < mb * bd), INVALID_SIZE);
        ensure!(!(p.colc == 0 && p.ldc < n), INVALID_SIZE);
        ensure!(self.ba == 1 && self.bb == 1 && self.bc == 1, INVALID_VALUE);
        self.go("bell", (mb, (n - 1) / 32 + 1, 1), (32, 32, 1), &args![p])
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn spmm(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    beta: *const c_void,
    mat_c: rocsparse_dnmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spmm_alg,
    stage: rocsparse_spmm_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    // rocsparse_spmm.cpp:738-773.
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(valid_op(trans_a) && valid_op(trans_b), INVALID_VALUE);
    ptr!(alpha);
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { SpMat::get(mat_a) }?;
    // SAFETY: as above.
    let b = unsafe { DnMat::get(mat_b) }?;
    ptr!(beta);
    // SAFETY: as above.
    let c = unsafe { DnMat::get(mat_c) }?;
    ensure!(valid_dt(compute_type), INVALID_VALUE);
    ensure!(compute_type == c.data_type, NOT_IMPLEMENTED);
    ensure!(alg <= rocsparse_spmm_alg_csr_merge_path, INVALID_VALUE);
    ensure!((rocsparse_spmm_stage_buffer_size..=rocsparse_spmm_stage_compute).contains(&stage), INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    if stage == rocsparse_spmm_stage_buffer_size {
        ptr!(buffer_size);
    }
    let t = compute_type;
    let compute = stage == rocsparse_spmm_stage_compute;
    // The scalars: read on the host in host pointer mode (rocSPARSE reads them there too), kept as pointers
    // in device mode.
    let (al, be) = if compute { (Sc::of(h, alpha, t)?, Sc::of(h, beta, t)?) } else { (Sc::value(0.0), Sc::value(0.0)) };
    let csr = a.format == rocsparse_format_csr;
    let csc = a.format == rocsparse_format_csc;
    let mut p = Mm {
        m: a.rows,
        n: c.cols,
        k: a.cols,
        nnz: a.nnz,
        ptr: a.row,
        ind: a.col,
        val: a.val,
        it: a.row_type as i64,
        jt: a.col_type as i64,
        at: a.data_type as i64,
        base: a.base as i64,
        sa: a.offsets_batch_stride,
        sv: a.columns_values_batch_stride,
        b: b.values,
        bt: b.data_type as i64,
        ldb: b.ld,
        sb: b.batch_stride,
        c: c.values,
        ldc: c.ld,
        sc: c.batch_stride,
        colc: (c.order == rocsparse_order_::rocsparse_order_column) as i64,
        ca: 0,
        cb: (trans_b == CT) as i64,
        alpha: al,
        beta: be,
        bd: a.block_dim,
        dirrow: (a.block_dir == rocsparse_direction_::rocsparse_direction_row) as i64,
        ell: a.ell_cols,
        tb: (trans_b != NONE) as i64,
        ob_col: (b.order == rocsparse_order_::rocsparse_order_column) as i64,
        buf: temp_buffer,
    };
    let mut op = Op {
        h,
        t,
        p,
        trans_a,
        trans_b,
        b_col: b.order == rocsparse_order_::rocsparse_order_column,
        ba: a.batch_count,
        bb: b.batch_count,
        bc: c.batch_count,
    };
    let size = |n: i64| {
        // SAFETY: checked above.
        unsafe { buffer_size.write(n as usize) };
        Ok(())
    };
    match a.format {
        _ if csr || csc => {
            let alg = match alg {
                rocsparse_spmm_alg_default | rocsparse_spmm_alg_csr | rocsparse_spmm_alg_csr_row_split => {
                    CsrAlg::RowSplit
                }
                rocsparse_spmm_alg_csr_nnz_split => CsrAlg::NnzSplit,
                rocsparse_spmm_alg_csr_merge_path => CsrAlg::MergePath,
                _ => return Err(INVALID_VALUE),
            };
            if csc {
                // rocsparse_cscmm_impl.cpp: A^T as CSR (columns become rows), A by A^T transposed, A^H as A^T
                // with A's values conjugated.
                (p.ptr, p.ind, p.it, p.jt) = (a.col, a.row, a.col_type as i64, a.row_type as i64);
                (p.m, p.k) = (a.cols, a.rows);
                op.trans_a = if trans_a == NONE { rocsparse_operation_transpose } else { NONE };
                p.ca = (trans_a == CT) as i64;
            } else {
                p.ca = (trans_a == CT) as i64;
            }
            let (it, jt) = (p.it as rocsparse_indextype, p.jt as rocsparse_indextype);
            // The stage's instantiation: (T, I, J, A) for the buffer size, (I, J, A) for the analysis, (T, I, J, A,
            // B, C) for the computation.
            let types =
                if stage == rocsparse_spmm_stage_preprocess { a_ok(a.data_type) } else { values_ok(t, a.data_type) };
            ensure!(csr_index_ok(it, jt) && types, INVALID_VALUE);
            op.p = p;
            match stage {
                rocsparse_spmm_stage_buffer_size => size(op.csrmm_buffer(alg)),
                rocsparse_spmm_stage_preprocess => op.csrmm_analysis(alg),
                _ => {
                    ensure!(b.data_type == a.data_type, INVALID_VALUE);
                    op.csrmm(alg)
                }
            }
        }
        rocsparse_format_coo => {
            let alg = match alg {
                rocsparse_spmm_alg_default | rocsparse_spmm_alg_coo_atomic => CooAlg::Atomic,
                rocsparse_spmm_alg_coo_segmented => CooAlg::Segmented,
                rocsparse_spmm_alg_coo_segmented_atomic => CooAlg::SegmentedAtomic,
                _ => return Err(INVALID_VALUE),
            };
            // COO: row and column indices of one type, batches of one stride (rocsparse_spmm.cpp's coomm call).
            (p.ptr, p.ind, p.sv, p.ca) = (a.row, a.col, a.batch_stride, (trans_a == CT) as i64);
            op.p = p;
            let types =
                if stage == rocsparse_spmm_stage_preprocess { a_ok(a.data_type) } else { values_ok(t, a.data_type) };
            ensure!(index_ok(a.row_type) && types, INVALID_VALUE);
            match stage {
                rocsparse_spmm_stage_buffer_size => size(op.coo_buffer(alg)),
                rocsparse_spmm_stage_preprocess => Ok(()),
                _ => {
                    ensure!(b.data_type == a.data_type, INVALID_VALUE);
                    op.coomm(alg)
                }
            }
        }
        rocsparse_format_bell => {
            ensure!(matches!(alg, rocsparse_spmm_alg_default | rocsparse_spmm_alg_bell), INVALID_VALUE);
            match stage {
                rocsparse_spmm_stage_buffer_size => size(0),
                rocsparse_spmm_stage_preprocess => Ok(()),
                _ => {
                    // rocsparse_bellmm.cpp's instantiations (C of A's type with f16 and bf16 never pass the
                    // compute type check above).
                    let types = index_ok(a.col_type) && values_ok(t, a.data_type) && b.data_type == a.data_type;
                    ensure!(types, INVALID_VALUE);
                    let bd = a.block_dim;
                    ensure!(bd != 0, INVALID_SIZE);
                    p.m = c.rows / bd;
                    p.k = if trans_a == NONE { a.cols } else { a.rows } / bd;
                    (p.ptr, p.it, p.sv) = (a.col, a.col_type as i64, a.batch_stride);
                    p.ca = (trans_a == CT) as i64;
                    op.p = p;
                    op.bellmm(a, b, c)
                }
            }
        }
        rocsparse_format_bsr => {
            ensure!(matches!(alg, rocsparse_spmm_alg_default | rocsparse_spmm_alg_bsr), INVALID_VALUE);
            match stage {
                rocsparse_spmm_stage_buffer_size => size(0),
                rocsparse_spmm_stage_preprocess => Ok(()),
                _ => {
                    let (it, jt) = (a.row_type, a.col_type);
                    let types = csr_index_ok(it, jt) && values_ok(t, a.data_type) && b.data_type == a.data_type;
                    ensure!(types, INVALID_VALUE);
                    p.ca = (trans_a == CT) as i64;
                    op.p = p;
                    op.bsrmm()
                }
            }
        }
        rocsparse_format_coo_aos | rocsparse_format_ell | rocsparse_format_sell => Err(NOT_IMPLEMENTED),
        _ => Err(INVALID_VALUE),
    }
}
