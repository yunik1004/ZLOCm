//! The BLAS functions of rocBLAS that cuBLAS has: rocBLAS's arguments are cuBLAS's in the same order (device
//! pointers and streams are CUDA's, libamdhip64 passing them through), so each converts its enumerations and
//! forwards (gemm, gemv and trsm, batched included); batched forms cuBLAS lacks call the unbatched function once per
//! batch. Those taking arrays of pointers read them on the device, as rocBLAS's kernels do: a kernel gathers each
//! batch's operands into workspace, packed, the calls run there and the written operands are scattered back, all in
//! the order of the handle's stream (so they are captured into graphs, and never wait for the stream). The functions
//! themselves are generated (`forward.rs`, `cargo xtask gen rocblas`) from the macros here.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::aux::device_memory;
use crate::check;
use crate::convert::*;
use crate::cublas::{self, Cu};
use crate::entry::{Scalar, Value};
use crate::handle::{Handle, cu_ok, driver};
use crate::kernels;
use crate::memory::Malloc;
use std::ffi::c_void;
use std::sync::OnceLock;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

/// rocBLAS functions taking a cuBLAS function's arguments: each `rocblas_x => cublasY(arg: type = convert)`
/// converts its arguments and calls `cublasY`, resolved on first use, with the handle's cuBLAS handle.
macro_rules! forward {
    ($($roc:ident => $cu:ident($($arg:ident: $ty:ty = $conv:ident),* $(,)?);)*) => {
        $(
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                static F: OnceLock<Option<unsafe extern "C" fn(Cu, $($ty),*) -> cublas::Status>> = OnceLock::new();
                // `ZLOCM_TENSILE=1`: the GEMMs on ROCm's own rocBLAS and Tensile's kernels (`real`).
                if crate::real::tensile_gemm(stringify!($roc))
                    && let Some(l) = crate::real::exact()
                {
                    return crate::real::real_call!(l, $roc(handle $(, $arg: $ty)*));
                }
                // SAFETY: the caller's handle.
                unsafe {
                    Handle::blas_answering(handle, |h| {
                        let raw = [$((stringify!($arg), Value::from($arg))),*];
                        if let Some(s) = crate::query::answer(h, stringify!($roc), &raw) {
                            return s;
                        }
                        $(let Some($arg) = crate::convert::$conv($arg) else { return rocblas_status_invalid_value };)*
                        let args = [$((stringify!($arg), Value::from($arg))),*];
                        or_return!(crate::argcheck::check(h, stringify!($roc), &raw));
                        or_return!(check::pointers(&args));
                        if host_result_in_capture(h, stringify!($roc), &args) {
                            return rocblas_status_internal_error;
                        }
                        let Some(f) = cublas::function(&F, concat!(stringify!($cu), "\0").as_bytes()) else {
                            return rocblas_status_not_implemented;
                        };
                        // SAFETY: the caller's arguments, which cuBLAS takes in the same order.
                        cublas::status(f(h.cublas, $($arg),*))
                    })
                }
            }
        )*
    };
}

fn batch_alpha<T>(h: &Handle, name: &str, args: &[(&str, Value)], alpha: *const T, batch: isize) -> *const T {
    if h.pointer_mode == 0 || h.batch_alpha_stride == 0 || !(name.contains("axpy") || name.contains("scal")) {
        return alpha;
    }
    let size = args
        .iter()
        .find_map(|(name, value)| {
            (*name == "alpha_type").then(|| match value {
                Value::Uint(ty) => elem_size(*ty as rocblas_datatype),
                _ => 0,
            })
        })
        .unwrap_or(size_of::<T>() as isize);
    alpha.wrapping_byte_offset(batch.wrapping_mul(h.batch_alpha_stride as isize).wrapping_mul(size))
}

macro_rules! scalar_for_batch {
    (alpha, $h:expr, $name:expr, $args:expr, $value:ident, $batch:expr) => {
        let $value = batch_alpha($h, $name, $args, $value, $batch);
    };
    ($field:ident, $h:expr, $name:expr, $args:expr, $value:ident, $batch:expr) => {};
}

/// Batched rocBLAS functions that cuBLAS has only one at a time: `rocblas_x(params) batch_count [operands; converted]
/// => cublasY(types) |b| (arguments of batch b)` calls `cublasY` once per batch, in order on the handle's stream. Each
/// operand given as an array of pointers (`x: write vector(n, incx; incx) {element bytes}`, its layout in a batch's
/// memory and the parameter of its increment or leading dimension) is gathered on the device into workspace, packed,
/// the calls get it there (`x[b]`, the parameter shadowed by the packed one) and the written ones are scattered back
/// ([`Gather`]); strided operands are offset in the arguments, and the strided forms `strided::plan` takes run
/// every batch in one launch of the generic kernels instead. `host` marks the families whose arrays hold host
/// pointers in host pointer mode ([`on_device`]). The rotm forms check as rocBLAS does first ([`rotm_batched`]).
macro_rules! batched {
    ($(
        $roc:ident($($arg:ident: $ty:ty),* $(,)?) $bc:ident $($host:ident)?
            [$($array:ident: $dir:ident $kind:ident($($dim:expr),*; $($ld:ident)?) {$size:expr}),*;
                $($conv:ident = $f:ident),*]
            => $cu:ident($($cty:ty),* $(,)?) |$b:ident| ($($e:expr),* $(,)?);
    )*) => {
        $(
            #[allow(unused_variables, unused_mut, clippy::unnecessary_cast)]
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                static F: OnceLock<Option<unsafe extern "C" fn(Cu, $($cty),*) -> cublas::Status>> = OnceLock::new();
                // SAFETY: the caller's handle.
                unsafe {
                    Handle::blas_answering(handle, |h| {
                        let raw = [$((stringify!($arg), Value::from($arg))),*];
                        if let Some(s) = crate::query::answer(h, stringify!($roc), &raw) {
                            return s;
                        }
                        $(let Some($conv) = crate::convert::$f($conv) else { return rocblas_status_invalid_value };)*
                        let args = [$((stringify!($arg), Value::from($arg))),*];
                        if let Some(s) = rotm_batched(h, stringify!($roc), &args) {
                            return s;
                        }
                        or_return!(crate::argcheck::check(h, stringify!($roc), &raw));
                        if $bc < 0 {
                            return rocblas_status_invalid_size;
                        }
                        or_return!(check::pointers(&args));
                        if host_result_in_capture(h, stringify!($roc), &args) {
                            return rocblas_status_internal_error;
                        }
                        let Some(f) = cublas::function(&F, concat!(stringify!($cu), "\0").as_bytes()) else {
                            return rocblas_status_not_implemented;
                        };
                        let host: &[&str] = &[$(stringify!($host))?];
                        $(let $array = ($array, $kind($($dim as i64),*), ($size) as i64, stringify!($dir) == "write");)*
                        let arrays: &[u64] = &[$($array.0.first() as u64),*];
                        let device = on_device(h, arrays, !host.is_empty());
                        $($(let $ld = if device { like($ld, $array.1.packed_ld) } else { $ld };)?)*
                        let g = if device && !arrays.is_empty() {
                            let ops = [$(($array.0.first() as u64, $array.1, $array.2, $array.3)),*];
                            Some(or_return!(Gather::new(h, $bc as i64, &ops, false)))
                        } else {
                            None
                        };
                        let mut k = 0;
                        $(let $array = match &g {
                            Some(g) => g.pointers($array.0, &mut k),
                            // SAFETY: arrays of `batch_count` pointers, as rocBLAS's batched functions take.
                            None => or_return!(pointers(h, $array.0, $bc as usize)),
                        };)*
                        // Strided forms: every batch in one launch of the generic kernels, where they take it.
                        let plan = if arrays.is_empty() { crate::strided::plan(h, stringify!($roc), &args) } else { None };
                        if let Some(p) = &plan {
                            return p.run(h);
                        }
                        for $b in 0..$bc as isize {
                            $(scalar_for_batch!($arg, h, stringify!($roc), &raw, $arg, $b);)*
                            // SAFETY: batch b's operands, which cuBLAS takes as the unbatched function's.
                            let s = cublas::status(f(h.cublas, $($e),*));
                            if s != rocblas_status_success {
                                return s;
                            }
                        }
                        g.as_ref().map_or(rocblas_status_success, |g| g.scatter(h))
                    })
                }
            }
        )*
    };
}

/// Batched functions on zlocm's own unbatched function: `rocblas_x(params) batch_count [operands] => rocblas_y |b|
/// (arguments of batch b)`, the operands as `batched!`'s, gathered into stream-ordered memory (the function borrows
/// the handle's); the strided forms `strided::plan` takes run every batch in one launch.
macro_rules! batched_own {
    ($(
        $roc:ident($($arg:ident: $ty:ty),* $(,)?) $bc:ident $($host:ident)?
            [$($array:ident: $dir:ident $kind:ident($($dim:expr),*; $($ld:ident)?) {$size:expr}),*]
            => $base:ident |$b:ident| ($($e:expr),* $(,)?);
    )*) => {
        $(
            #[allow(unused_variables, unused_mut, clippy::unnecessary_cast)]
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                // SAFETY: the caller's handle.
                unsafe {
                    Handle::blas_answering(handle, |h| {
                        let raw = [$((stringify!($arg), Value::from($arg))),*];
                        if let Some(s) = crate::query::answer(h, stringify!($roc), &raw) {
                            return s;
                        }
                        or_return!(crate::argcheck::check(h, stringify!($roc), &raw));
                        if $bc < 0 {
                            return rocblas_status_invalid_size;
                        }
                        let host: &[&str] = &[$(stringify!($host))?];
                        // Strided forms (gemmt, the _64 rotg and rotmg): every batch in one launch of the generic
                        // kernels, where `strided::plan` takes them; else batch by batch, which checks the rest.
                        let strided = <[&str]>::is_empty(&[$(stringify!($array)),*]);
                        if strided && check::pointers(&raw).is_ok() {
                            if let Some(p) = crate::strided::plan(h, stringify!($roc), &raw) {
                                return p.run(h);
                            }
                        }
                        $(let $array = ($array, $kind($($dim as i64),*), ($size) as i64, stringify!($dir) == "write");)*
                        let arrays: &[u64] = &[$($array.0.first() as u64),*];
                        let device = on_device(h, arrays, !host.is_empty());
                        $($(let $ld = if device { like($ld, $array.1.packed_ld) } else { $ld };)?)*
                        let g = if device && !arrays.is_empty() {
                            let ops = [$(($array.0.first() as u64, $array.1, $array.2, $array.3)),*];
                            Some(or_return!(Gather::new(h, $bc as i64, &ops, true)))
                        } else {
                            None
                        };
                        let mut k = 0;
                        $(let $array = match &g {
                            Some(g) => g.pointers($array.0, &mut k),
                            // SAFETY: arrays of `batch_count` pointers, as rocBLAS's batched functions take.
                            None => or_return!(pointers(h, $array.0, $bc as usize)),
                        };)*
                        for $b in 0..$bc as isize {
                            $(scalar_for_batch!($arg, h, stringify!($roc), &raw, $arg, $b);)*
                            // SAFETY: batch b's operands.
                            let s = $base(handle, $($e),*);
                            if s != rocblas_status_success {
                                return s;
                            }
                        }
                        g.as_ref().map_or(rocblas_status_success, |g| g.scatter(h))
                    })
                }
            }
        )*
    };
}

/// `_64` functions on their 32-bit function: `rocblas_x_64(params) [64-bit integers] => rocblas_x(arguments)`.
macro_rules! narrow {
    ($($roc:ident($($arg:ident: $ty:ty),* $(,)?) [$($n:ident),*] => $twin:ident($($a:ident),* $(,)?);)*) => {
        $(
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                $(let Ok($n) = i32::try_from($n) else { return rocblas_status_invalid_size };)*
                // SAFETY: the caller's arguments.
                unsafe { $twin(handle, $($a),*) }
            }
        )*
    };
}

/// rocBLAS's checks of the batched and strided-batched rotm (`rocblas_rotm_*batched_impl`), when `name` is one: success
/// for no work (`n` or `batch_count` not positive), then a null param, the strided form's quick return in host pointer
/// mode (param's flag -2, shared by the batches), null x or y, and in host pointer mode the input numerics check of x
/// and y then `rocblas_status_not_implemented` (rocBLAS's launcher has no host mode for them); `None` to go on.
fn rotm_batched(h: &Handle, name: &str, args: &[(&str, Value)]) -> Option<rocblas_status> {
    if !name.contains("rotm_") || !name.contains("batched") {
        return None;
    }
    let int = |k: &str| {
        args.iter().find(|(n, _)| *n == k).and_then(|(_, v)| match *v {
            Value::Int(i) => Some(i),
            _ => None,
        })
    };
    let ptr = |k: &str| {
        args.iter().find(|(n, _)| *n == k).and_then(|(_, v)| match *v {
            Value::Ptr(p, kind) => Some((p, kind)),
            _ => None,
        })
    };
    if int("n").unwrap_or(0) <= 0 || int("batch_count").unwrap_or(0) <= 0 {
        return Some(rocblas_status_success);
    }
    let (param, kind) = ptr("param")?;
    if param.is_null() {
        return Some(rocblas_status_invalid_pointer);
    }
    let host = h.pointer_mode == 0;
    if host && int("stride_param") == Some(0) {
        // SAFETY: the caller's param on the host, of its type.
        let flag = unsafe {
            match kind {
                Scalar::F32 => f64::from(*param.cast::<f32>()),
                _ => *param.cast::<f64>(),
            }
        };
        if flag == -2.0 {
            return Some(rocblas_status_success);
        }
    }
    let (Some((x, _)), Some((y, _))) = (ptr("x"), ptr("y")) else { return None };
    if x.is_null() || y.is_null() {
        return Some(rocblas_status_invalid_pointer);
    }
    // After the input numerics check (`check::numerics`, around the call), the refusal.
    host.then_some(rocblas_status_not_implemented)
}

/// Whether the cuBLAS function `name` (a rocBLAS name) would wait for its result to reach the host in a capture of
/// the handle's stream: a reduction (dot, nrm2, asum, amax, amin) of a nonempty vector in host pointer mode (cuBLAS
/// writes the result of an empty one on the host; rotg and rotmg compute on the host). It then returns
/// `rocblas_status_internal_error` (rocBLAS's status there) before cuBLAS invalidates the capture.
fn host_result_in_capture(h: &Handle, name: &str, args: &[(&str, Value)]) -> bool {
    const REDUCTIONS: [&str; 5] = ["dot", "nrm2", "asum", "amax", "amin"];
    let empty = |arg: &str| args.iter().any(|(n, v)| *n == arg && matches!(v, Value::Int(i) if *i <= 0));
    h.pointer_mode == 0
        && REDUCTIONS.iter().any(|r| name.contains(r))
        && !empty("n")
        && !empty("batch_count")
        && h.host_result_in_capture()
}

/// An array of pointers as rocBLAS's batched functions take it: typed, or untyped (`_batched_ex`).
pub trait Array: Copy {
    type Elem: Copy;
    fn first(self) -> *const Self::Elem;
    /// The pointer of address `a`.
    fn at(a: u64) -> Self::Elem;
}
impl<T> Array for *const *const T {
    type Elem = *const T;
    fn first(self) -> *const *const T {
        self
    }
    fn at(a: u64) -> *const T {
        a as *const T
    }
}
impl<T> Array for *const *mut T {
    type Elem = *mut T;
    fn first(self) -> *const *mut T {
        self
    }
    fn at(a: u64) -> *mut T {
        a as *mut T
    }
}
impl Array for *const c_void {
    type Elem = *const c_void;
    fn first(self) -> *const *const c_void {
        self.cast()
    }
    fn at(a: u64) -> *const c_void {
        a as *const c_void
    }
}
impl Array for *mut c_void {
    type Elem = *mut c_void;
    fn first(self) -> *const *mut c_void {
        self.cast_const().cast()
    }
    fn at(a: u64) -> *mut c_void {
        a as *mut c_void
    }
}

/// Where a batched operand lies in each batch's memory: `rows` x `cols` elements `ld` apart (a vector: one row, its
/// increment's magnitude apart, from its lowest address), and the increment or leading dimension the calls get for it
/// packed in the workspace. An operand of a leading dimension below its rows has none (the call refuses it).
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    rows: i64,
    cols: i64,
    ld: i64,
    pub packed_ld: i64,
}

/// A vector of `n` elements `inc` apart (one element if `inc` is 0); packed, `inc`'s sign.
pub fn vector(n: i64, inc: i64) -> Layout {
    let cols = if n <= 0 {
        0
    } else if inc == 0 {
        1
    } else {
        n
    };
    Layout { rows: 1, cols, ld: inc.unsigned_abs().max(1) as i64, packed_ld: inc.signum() }
}

/// A `rows` x `cols` matrix of leading dimension `ld`; packed, `rows` (at least 1).
pub fn matrix(rows: i64, cols: i64, ld: i64) -> Layout {
    if ld < rows.max(1) {
        return Layout { rows: 0, cols: 0, ld, packed_ld: ld };
    }
    let empty = rows <= 0 || cols <= 0;
    Layout { rows: if empty { 0 } else { rows }, cols: if empty { 0 } else { cols }, ld, packed_ld: rows.max(1) }
}

/// A packed triangle of order `n`.
pub fn packed(n: i64) -> Layout {
    let len = if n > 0 { n * (n + 1) / 2 } else { 0 };
    Layout { rows: len, cols: 1, ld: len.max(1), packed_ld: 0 }
}

/// `n` scalars.
pub fn scalars(n: i64) -> Layout {
    Layout { rows: n, cols: 1, ld: n, packed_ld: 0 }
}

/// Whether the operation `t` (rocBLAS's or cuBLAS's) is "none".
pub fn nt(t: i64) -> bool {
    t == rocblas_operation_::rocblas_operation_none as i64 || t == 0
}

/// Whether the side `s` (rocBLAS's or cuBLAS's) is "left".
pub fn left(s: i64) -> bool {
    s == rocblas_side_::rocblas_side_left as i64 || s == 0
}

/// `v` as the type of `_like` (an increment or leading dimension, which `v` does not exceed).
pub fn like<T: TryFrom<i64> + Copy>(like: T, v: i64) -> T {
    T::try_from(v).unwrap_or(like)
}

/// Whether the arrays of pointers `arrays` are read on the device: when each is device memory (or host memory the
/// device maps) or null, except in host pointer mode for the `host` families (rotg, rotmg), whose arrays rocBLAS
/// reads on the host there. Arrays in the host's pageable memory (rocBLAS takes device arrays; zlocm takes
/// those too) are read on the host.
fn on_device(h: &Handle, arrays: &[u64], host: bool) -> bool {
    !(host && h.pointer_mode == 0) && arrays.iter().all(|&a| a == 0 || device_memory(a))
}

/// Operands of a batched call gathered from their arrays of pointers into workspace on the handle's stream, each
/// batch's packed one after another (`batch_gather`, which reads the arrays on the device and skips null pointers);
/// the written ones are scattered back by [`Gather::scatter`]. The workspace is returned when it is dropped, in the
/// stream's order.
pub struct Gather {
    _memory: Malloc,
    ops: Vec<(u64, Layout, i64, bool, u64)>,
    batches: i64,
}

impl Gather {
    /// Gathers `ops` (array, layout, element bytes, whether written) of `batches` batches into the handle's memory,
    /// or stream-ordered memory where it cannot serve them or when `stream_ordered`.
    pub fn new(
        h: &mut Handle,
        batches: i64,
        ops: &[(u64, Layout, i64, bool)],
        stream_ordered: bool,
    ) -> Result<Self, rocblas_status> {
        if batches > 0 && ops.iter().any(|o| o.0 == 0) {
            return Err(rocblas_status_invalid_pointer);
        }
        // At least an element each, so no operand is null.
        let bytes = |&(_, l, size, _): &(u64, Layout, i64, bool)| (l.rows * l.cols * batches).max(1) * size.max(1);
        let sizes: Vec<usize> = ops.iter().map(|o| bytes(o) as usize).collect();
        let m = h.scratch(&sizes, stream_ordered);
        if !m.success {
            return Err(rocblas_status_memory_error);
        }
        let g = Gather {
            ops: ops.iter().zip(&m.pointers).map(|(&(a, l, size, w), &p)| (a, l, size, w, p)).collect(),
            _memory: m,
            batches,
        };
        for &op in &g.ops {
            g.copy(h, op, false)?;
        }
        Ok(g)
    }

    /// Operand `op` between its batches' memory and the workspace.
    fn copy(
        &self,
        h: &Handle,
        (array, l, size, _, ws): (u64, Layout, i64, bool, u64),
        scatter: bool,
    ) -> Result<(), rocblas_status> {
        let count = l.rows * l.cols;
        if count == 0 || self.batches <= 0 || !matches!(size, 1 | 2 | 4 | 8 | 16) {
            return Ok(());
        }
        let mut shape = kernels::linear(count);
        shape.grid.1 = self.batches.min(65535) as u32;
        let stride = count * size;
        let scatter = i32::from(scatter);
        let args = zlocm_kernels::args![array, self.batches, l.rows, l.cols, l.ld, size, ws, stride, scatter];
        // SAFETY: arrays of `batches` pointers to the layout's elements, and workspace for each batch's.
        crate::handle::ok(unsafe { kernels::launch(h, "batch_gather", shape, &args) })
    }

    /// The batches' pointers of the next operand (`k`, counted up) in the workspace, as `array`'s.
    pub fn pointers<A: Array>(&self, _array: A, k: &mut usize) -> Vec<A::Elem> {
        let (_, l, size, _, ws) = self.ops[*k];
        *k += 1;
        let stride = (l.rows * l.cols * size) as u64;
        (0..self.batches.max(0) as u64).map(|b| A::at(ws + b * stride)).collect()
    }

    /// Scatters the written operands back to their batches' memory.
    pub fn scatter(&self, h: &Handle) -> rocblas_status {
        for &op in self.ops.iter().filter(|o| o.3) {
            if let Err(s) = self.copy(h, op, true) {
                return s;
            }
        }
        rocblas_status_success
    }
}

/// The `n` pointers of the array `array`, read on the host: directly from the host's memory, else (device memory)
/// on the handle's stream once the work before is done, which a capture of the stream refuses
/// (`rocblas_status_internal_error`: reading them would invalidate it).
///
/// # Safety
/// `array` holds `n` pointers.
pub unsafe fn pointers<A: Array>(h: &Handle, array: A, n: usize) -> Result<Vec<A::Elem>, rocblas_status> {
    let mut out = Vec::<A::Elem>::with_capacity(n);
    let array = array.first();
    if n == 0 {
        return Ok(out);
    }
    if array.is_null() {
        return Err(rocblas_status_invalid_pointer);
    }
    if !device_memory(array as u64) {
        // SAFETY: the caller's n pointers in host memory.
        return Ok(unsafe { std::slice::from_raw_parts(array, n) }.to_vec());
    }
    if h.capturing()? {
        crate::log::internal("arrays of pointers are read on the host: not in a stream being captured");
        return Err(rocblas_status_internal_error);
    }
    let d = driver()?;
    // SAFETY: n elements of the array into the vector's room, then waited for.
    unsafe {
        cu_ok((d.cuMemcpyAsync)(out.as_mut_ptr() as u64, array as u64, n * size_of::<A::Elem>(), h.stream))?;
        cu_ok((d.cuStreamSynchronize)(h.stream))?;
        out.set_len(n);
    }
    Ok(out)
}

include!("forward.rs");
