//! What the triangular solves and factorizations share: cuSPARSE's typed functions by value type (`tnv!`), its
//! analysis objects, and the pivots rocSPARSE reports (`Pivot`), found by zlocm's kernels (`cu/prec.cu`).
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

/// Calls cuSPARSE's function of `T`'s letter, `tnv!(T, bsrsv2_solve(h, ...))` calling `cusparseDbsrsv2_solve` for
/// `f64`, each argument cast with `as _` (value pointers to cuSPARSE's types of the same layout).
macro_rules! tnv {
    ($T:ty, $name:ident($($a:expr),* $(,)?)) => {
        paste::paste! {
            match <$T as $crate::core::Scalar>::T {
                "s" => $crate::nv::nv!([<cusparseS $name>]($($a as _),*)),
                "d" => $crate::nv::nv!([<cusparseD $name>]($($a as _),*)),
                "c" => $crate::nv::nv!([<cusparseC $name>]($($a as _),*)),
                _ => $crate::nv::nv!([<cusparseZ $name>]($($a as _),*)),
            }
        }
    };
}
pub(crate) use tnv;

/// `INVALID_POINTER` when an array of `n` (> 0) values is null.
macro_rules! arr {
    ($n:expr, $($p:expr),+ $(,)?) => {
        if ($n as i64) > 0 {
            $crate::core::ptr!($($p),+);
        }
    };
}
pub(crate) use arr;

/// The kinds of cuSPARSE analysis objects.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Bsrsv2,
    Bsrsm2,
    Csrilu02,
    Csric02,
    Bsrilu02,
    Bsric02,
}

/// A cuSPARSE analysis object and the buffer its analysis and later calls use, destroyed when dropped.
pub struct Analysis {
    pub info: *mut c_void,
    pub buffer: DevMem,
    kind: Kind,
}

impl Analysis {
    /// A new object of `kind` and a buffer of `bytes` sized by `size(info)`.
    pub fn new(h: &Handle, kind: Kind, size: impl FnOnce(*mut c_void) -> Result<usize>) -> Result<Self> {
        let mut info: *mut c_void = std::ptr::null_mut();
        let p = &mut info as *mut *mut c_void;
        match kind {
            Kind::Bsrsv2 => crate::nv::nv!(cusparseCreateBsrsv2Info(p.cast())),
            Kind::Bsrsm2 => crate::nv::nv!(cusparseCreateBsrsm2Info(p.cast())),
            Kind::Csrilu02 => crate::nv::nv!(cusparseCreateCsrilu02Info(p.cast())),
            Kind::Csric02 => crate::nv::nv!(cusparseCreateCsric02Info(p.cast())),
            Kind::Bsrilu02 => crate::nv::nv!(cusparseCreateBsrilu02Info(p.cast())),
            Kind::Bsric02 => crate::nv::nv!(cusparseCreateBsric02Info(p.cast())),
        }?;
        let mut a = Self { info, buffer: DevMem::new(h.stream, 1)?, kind };
        let bytes = size(info)?;
        a.buffer = DevMem::new(h.stream, bytes.max(1))?;
        Ok(a)
    }

    pub fn buf(&self) -> *mut c_void {
        self.buffer.as_ptr()
    }
}

impl Drop for Analysis {
    fn drop(&mut self) {
        let Ok(lib) = crate::nv::lib() else { return };
        let i = self.info;
        // SAFETY: an object this value made.
        unsafe {
            match self.kind {
                Kind::Bsrsv2 => (lib.cusparseDestroyBsrsv2Info)(i.cast()),
                Kind::Bsrsm2 => (lib.cusparseDestroyBsrsm2Info)(i.cast()),
                Kind::Csrilu02 => (lib.cusparseDestroyCsrilu02Info)(i.cast()),
                Kind::Csric02 => (lib.cusparseDestroyCsric02Info)(i.cast()),
                Kind::Bsrilu02 => (lib.cusparseDestroyBsrilu02Info)(i.cast()),
                Kind::Bsric02 => (lib.cusparseDestroyBsric02Info)(i.cast()),
            }
        };
    }
}

/// `mode` bits of the pivot scans (`PIV_*` of `cu/prec.cu`).
pub const STRUCTURAL: u32 = 1;
pub const ZERO: u32 = 2;
pub const NEAR: u32 = 4;
pub const CHOLESKY: u32 = 8;

/// The pivots an analysis, solve or factorization found, in device memory: the smallest zero pivot and the smallest
/// singular pivot, each a row (or block row) plus the index base, `i32::MAX` for none.
pub struct Pivot {
    pub mem: DevMem,
}

impl Pivot {
    fn new(h: &Handle) -> Result<Self> {
        let p = Self { mem: DevMem::new(h.stream, 8)? };
        p.reset(h)?;
        Ok(p)
    }

    /// The pivots of `info` under `key`, made (with none found) when there are none.
    pub fn of(h: &Handle, info: &mut MatInfo, key: &str) -> Result<Rc<Pivot>> {
        if let Some(p) = info.slot::<Pivot>(key) {
            return Ok(p);
        }
        info.set(key, Pivot::new(h)?);
        Ok(info.slot::<Pivot>(key).expect("just set"))
    }

    /// No pivot found.
    pub fn reset(&self, h: &Handle) -> Result {
        upload(h.stream, self.mem.as_ptr::<i32>(), &[i32::MAX, i32::MAX])
    }

    pub fn ptr(&self) -> *mut i32 {
        self.mem.as_ptr()
    }

    /// The zero pivot and the smallest of both, each -1 for none.
    pub fn read(&self, h: &Handle) -> Result<(i32, i32)> {
        let v = download(h.stream, self.mem.as_ptr::<i32>(), 2)?;
        let f = |p: i32| if p == i32::MAX { -1 } else { p };
        Ok((f(v[0]), f(v[0].min(v[1]))))
    }

    /// Scans the diagonal of a CSR matrix (`val` may be null for structural checks only).
    pub fn scan_csr<T: Scalar>(
        &self,
        h: &Handle,
        m: i64,
        ptr: *const i32,
        ind: *const i32,
        val: *const T,
        base: i32,
        mode: u32,
        tol: f64,
    ) -> Result {
        if m == 0 {
            return Ok(());
        }
        let piv = self.ptr();
        let name = format!("diag_scan_{}", T::T);
        // SAFETY: the matrix arrays hold what `m` and `ptr` say; `piv` two values.
        unsafe { h.launch(&kernels::prec, &name, m as u64, &args![m, ptr, ind, val, base, mode, tol, piv]) }
    }

    /// Scans the diagonal blocks of a BSR matrix.
    pub fn scan_bsr<T: Scalar>(
        &self,
        h: &Handle,
        mb: i64,
        bs: i32,
        ptr: *const i32,
        ind: *const i32,
        val: *const T,
        base: i32,
        mode: u32,
        tol: f64,
    ) -> Result {
        if mb == 0 {
            return Ok(());
        }
        let piv = self.ptr();
        let name = format!("bsr_diag_scan_{}", T::T);
        // SAFETY: as `scan_csr`, with blocks of `bs` x `bs` values.
        unsafe { h.launch(&kernels::prec, &name, mb as u64, &args![mb, bs, ptr, ind, val, base, mode, tol, piv]) }
    }
}

/// Answers a `*_zero_pivot` or `*_singular_pivot` call: writes the position (`-1` for none) through `position`,
/// a host or device pointer by the pointer mode, and returns `ZERO_PIVOT` when there is a zero pivot (singular
/// pivots are reported with success).
///
/// # Safety
/// `handle` and `info` are null or valid objects; `position` is null or valid for a write.
pub unsafe fn report(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
    key: &str,
    singular: bool,
) -> Result {
    // SAFETY: the caller's.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the caller's.
    let info = unsafe { MatInfo::get(info) }?;
    ptr!(position);
    let (zero, any) = match info.slot::<Pivot>(key) {
        Some(p) => p.read(h)?,
        None => (-1, -1),
    };
    let pos = if singular { any } else { zero };
    if h.device_scalars() {
        upload(h.stream, position, &[pos])?;
    } else {
        // SAFETY: a host pointer in host mode, the caller's.
        unsafe { position.write(pos) };
    }
    if !singular && zero != -1 { Err(ZERO_PIVOT) } else { Ok(()) }
}

/// y = alpha * x on the handle's stream.
pub fn scale_copy<T: Scalar>(h: &Handle, n: i64, alpha: Scal<T>, x: *const T, y: *mut T) -> Result {
    if n == 0 {
        return Ok(());
    }
    // SAFETY: `x` and `y` hold `n` values, the caller's.
    unsafe { h.launch(&kernels::prec, &format!("scale_copy_{}", T::T), n as u64, &args![n, alpha, x, y]) }
}

/// Copies `rows` rows of `cols` values from a row-major array with leading dimension `lds` to one with `ldd`.
pub fn strided_copy<T: Scalar>(
    h: &Handle,
    rows: i64,
    cols: i64,
    src: *const T,
    lds: i64,
    dst: *mut T,
    ldd: i64,
) -> Result {
    if rows == 0 || cols == 0 {
        return Ok(());
    }
    let n = (rows * cols) as u64;
    // SAFETY: both arrays hold the rows, the caller's.
    unsafe { h.launch(&kernels::prec, &format!("strided_copy_{}", T::T), n, &args![rows, cols, src, lds, dst, ldd]) }
}

/// `INVALID_VALUE` unless `op` is a rocSPARSE operation.
pub fn check_op(op: rocsparse_operation) -> Result {
    use rocsparse_operation_::*;
    ensure!(
        op == rocsparse_operation_none
            || op == rocsparse_operation_transpose
            || op == rocsparse_operation_conjugate_transpose,
        INVALID_VALUE
    );
    Ok(())
}

/// `INVALID_VALUE` unless `d` is a rocSPARSE direction.
pub fn check_dir(d: rocsparse_direction) -> Result {
    ensure!(d <= rocsparse_direction_::rocsparse_direction_column, INVALID_VALUE);
    Ok(())
}

/// `INVALID_VALUE` unless the policies are rocSPARSE's.
pub fn check_policy(analysis: Option<rocsparse_analysis_policy>, solve: rocsparse_solve_policy) -> Result {
    ensure!(analysis.is_none_or(|a| a <= rocsparse_analysis_policy_::rocsparse_analysis_policy_force), INVALID_VALUE);
    ensure!(solve == rocsparse_solve_policy_::rocsparse_solve_policy_auto, INVALID_VALUE);
    Ok(())
}

/// The bytes rocSPARSE's buffer-size functions report for buffers zlocm does not use (cuSPARSE's buffers live with
/// the analyses): at least something callers can allocate.
pub const SMALL_BUFFER: usize = 256;

/// cuSPARSE's solve policy (levels used).
pub const USE_LEVEL: u32 = 1;
