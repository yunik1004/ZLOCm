//! What the triangular solves, factorizations and tridiagonal solves share: the pivots rocSPARSE reports
//! (`Pivot`) and the policy checks.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use std::rc::Rc;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

/// `INVALID_POINTER` when an array of `n` (> 0) values is null (`ROCSPARSE_CHECKARG_ARRAY`).
macro_rules! arr {
    ($n:expr, $($p:expr),+ $(,)?) => {
        $(if ($n as i64) > 0 && $p.is_null() {
            $crate::debug::arg_error(
                stringify!($p),
                $crate::core::INVALID_POINTER,
                $crate::debug::Wrong::Array(stringify!($n), $n as i64),
                file!(),
                line!(),
            );
            return Err($crate::core::INVALID_POINTER);
        })+
    };
}
pub(crate) use arr;

/// The pivots an analysis, solve or factorization found, in device memory (rocSPARSE's `position_t`): the smallest
/// zero pivot and the smallest singular pivot, each a row (or block row) plus the index base, the largest value of
/// their type for none. Positions are 32-bit (`[zero, singular]`) or, for solves of 64-bit indices (`wide`), one
/// 64-bit zero pivot.
pub struct Pivot {
    pub mem: DevMem,
    wide: std::cell::Cell<bool>,
}

impl Pivot {
    fn new(h: &Handle) -> Result<Self> {
        let p = Self { mem: DevMem::new(h.stream, 3 * size_of::<i64>())?, wide: std::cell::Cell::new(false) };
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
        if self.wide.get() {
            upload(h.stream, self.mem.as_ptr::<i64>(), &[i64::MAX, i64::MAX])
        } else {
            upload(h.stream, self.mem.as_ptr::<i32>(), &[i32::MAX, i32::MAX])
        }
    }

    /// Positions of 64-bit indices (`wide`) or 32-bit ones, none found (rocSPARSE's `create_position_async`).
    pub fn reset_as(&self, h: &Handle, wide: bool) -> Result {
        self.wide.set(wide);
        self.reset(h)
    }

    /// No zero pivot, enqueued on the stream (rocSPARSE's `assign_async` of the largest value).
    pub fn clear_zero_async(&self, h: &Handle) -> Result {
        let byte = if self.wide.get() { 8 } else { 4 };
        let p = self.mem.as_ptr::<u8>();
        // The largest value: 0xff.. then 0x7f in the last (little-endian) byte.
        memset(h.stream, p.cast(), 0xff, byte - 1)?;
        // SAFETY: the memory holds 16 bytes.
        memset(h.stream, unsafe { p.add(byte - 1) }.cast(), 0x7f, 1)
    }

    /// A copy of these pivots, copied on `stream`.
    pub fn duplicate(&self, stream: zlocm_cuda::CUstream) -> Result<Self> {
        let own = Self { mem: DevMem::new(stream, 3 * size_of::<i64>())?, wide: self.wide.clone() };
        copy(stream, own.mem.as_ptr(), self.mem.as_ptr(), 16)?;
        Ok(own)
    }

    pub fn ptr(&self) -> *mut i32 {
        self.mem.as_ptr()
    }

    /// The zero pivot and the smallest of both, each -1 for none.
    pub fn read(&self, h: &Handle) -> Result<(i64, i64)> {
        if self.wide.get() {
            let v = download(h.stream, self.mem.as_ptr::<i64>(), 1)?;
            let z = if v[0] == i64::MAX { -1 } else { v[0] };
            return Ok((z, z));
        }
        let v = download(h.stream, self.mem.as_ptr::<i32>(), 2)?;
        let f = |p: i32| if p == i32::MAX { -1 } else { p as i64 };
        Ok((f(v[0]), f(v[0].min(v[1]))))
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
    let pos = (if singular { any } else { zero }) as i32;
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
