//! What the BLAS functions of `blas.rs`'s macros (those forwarded to cuBLAS, a call per batch, or on zlocm's own
//! unbatched function) report in a device memory size query (`rocblas_start_device_memory_size_query`): exactly
//! rocBLAS 7.2.4's, at the point of its `*_impl` where it answers. Most answer `rocblas_status_size_unchanged` first
//! (`RETURN_ZERO_DEVICE_MEMORY_SIZE_IF_QUERIED`); the reductions (asum, nrm2, iamax, iamin, dot and the batched
//! `_ex` forms) and gemv report their workspace first, `size_unchanged` for no work; hemv, symv, tbmv, tpmv, trmv
//! and trsv check their arguments first (`argcheck`) and report theirs after; syrk and herk report the GEMM-only
//! algorithm's workspace where rocBLAS takes it (gfx942 and gfx90a only). The formulas are rocBLAS's own
//! (`csrc/query.cpp`); the argument values are rocBLAS's (enumerations unconverted).

use crate::argcheck;
use crate::entry::Value;
use crate::handle::Handle;
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

unsafe extern "C" {
    fn zlocm_rbq_reduction(api64: i32, nb: i32, to: usize, n: i64, incx: i64, incy: i64, batch_count: i64) -> usize;
    fn zlocm_rbq_single_pass(api64: i32, nb: i32, to: usize, n: i64, batch_count: i64) -> usize;
    fn zlocm_rbq_gemv(api64: i32, to: u8, trans_a: i32, m: i64, n: i64, batch_count: i64) -> usize;
    fn zlocm_rbq_hemv_symv(t: u8, n: i64, batch_count: i64) -> usize;
    fn zlocm_rbq_syrk(t: u8, n: i64, k: i64, batch_count: i64, size: *mut usize) -> bool;
}

/// `ROCBLAS_ASUM_NB`, `ROCBLAS_NRM2_NB` and `ROCBLAS_DOT_NB` (`rocblas_block_sizes.h`).
const REDUCTION_NB: i32 = 512;
/// `ROCBLAS_IAMAX_NB`.
const IAMAX_NB: i32 = 1024;

/// How a function takes its batches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Batch {
    One,
    Batched,
    Strided,
}

/// A rocBLAS BLAS function by its name: its family (`gemv`, `dot` for dot, dotu and dotc, `iamax`; an `_ex`
/// function's name without `_ex`), the letter of its element type (`s`, `d`, `c`, `z`, `h` half, `b` bfloat16;
/// `x`'s for the reductions, the input's for mixed gemv, `?` for the `_ex` functions, which take theirs as
/// arguments), its batches, whether it is the `_64` API and an `_ex` function.
#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    pub family: &'a str,
    pub t: u8,
    pub batch: Batch,
    pub api64: bool,
    pub ex: bool,
}

/// The [`Call`] of the rocBLAS function `name`.
pub fn parse(name: &str) -> Option<Call<'_>> {
    let base = name.strip_prefix("rocblas_")?;
    let (base, api64) = base.strip_suffix("_64").map_or((base, false), |b| (b, true));
    let (base, ex) = base.strip_suffix("_ex").map_or((base, false), |b| (b, true));
    let (base, batch) = if let Some(b) = base.strip_suffix("_strided_batched") {
        (b, Batch::Strided)
    } else if let Some(b) = base.strip_suffix("_batched") {
        (b, Batch::Batched)
    } else {
        (base, Batch::One)
    };
    let (family, t) = if ex {
        (base, b'?')
    } else {
        match base {
            "scasum" | "scnrm2" | "csscal" | "csrot" => (&base[2..], b'c'),
            "dzasum" | "dznrm2" | "zdscal" | "zdrot" => (&base[2..], b'z'),
            "hshgemv" | "hssgemv" => ("gemv", b'h'),
            "tstgemv" | "tssgemv" => ("gemv", b'b'),
            "bfdot" => ("dot", b'b'),
            _ if base.starts_with('i') => (&base[2..], *base.as_bytes().get(1)?),
            _ => (&base[1..], *base.as_bytes().first()?),
        }
    };
    if !matches!(t, b's' | b'd' | b'c' | b'z' | b'h' | b'b' | b'?') {
        return None;
    }
    let family = match family {
        "dotu" | "dotc" => "dot",
        f => f,
    };
    Some(Call { family, t, batch, api64, ex })
}

/// The call's arguments by rocBLAS's parameter names.
pub struct Args<'a>(pub &'a [(&'a str, Value)]);

impl Args<'_> {
    /// The integer argument `name` (or the first of `names` the call has).
    pub fn int(&self, names: &[&str]) -> Option<i64> {
        names.iter().find_map(|name| {
            self.0.iter().find(|(n, _)| n == name).and_then(|(_, v)| match *v {
                Value::Int(i) => Some(i),
                Value::Uint(u) => i64::try_from(u).ok(),
                _ => None,
            })
        })
    }
    /// The pointer argument `name`, if the call has it.
    pub fn ptr(&self, name: &str) -> Option<*const std::ffi::c_void> {
        self.0.iter().find(|(n, _)| *n == name).and_then(|(_, v)| match *v {
            Value::Ptr(p, _) => Some(p),
            _ => None,
        })
    }
    /// `batch_count`, 1 for an unbatched function.
    pub fn batch_count(&self) -> i64 {
        self.int(&["batch_count"]).unwrap_or(1)
    }
}

/// Bytes of an element of type letter `t`.
fn bytes(t: u8) -> usize {
    match t {
        b'h' | b'b' => 2,
        b's' => 4,
        b'd' | b'c' => 8,
        b'z' => 16,
        _ => 0,
    }
}

/// The real type of type letter `t` (`real_t<T>`).
fn real(t: u8) -> u8 {
    match t {
        b'c' => b's',
        b'z' => b'd',
        t => t,
    }
}

/// Bytes of an element of the `rocblas_datatype` `t` as `rocblas_reduction_workspace_size`'s switch on it takes it
/// (f16, bf16, f32, f64 and their complex f32 and f64; 0 for the others).
fn datatype_bytes(t: i64) -> usize {
    use zlocm_rocblas_sys::rocblas_datatype_::*;
    match u32::try_from(t).unwrap_or(u32::MAX) {
        rocblas_datatype_f16_r | rocblas_datatype_bf16_r => 2,
        rocblas_datatype_f32_r => 4,
        rocblas_datatype_f64_r | rocblas_datatype_f32_c => 8,
        rocblas_datatype_f64_c => 16,
        _ => 0,
    }
}

/// rocBLAS's `rocblas_dot_WIN<T>()` (`blas1/rocblas_dot.hpp`) of an element of `bytes` bytes.
pub fn dot_win(bytes: usize) -> i32 {
    if bytes >= 8 {
        2
    } else if bytes >= 4 {
        4
    } else {
        8
    }
}

/// `rocblas_reduction_workspace_size<API_INT, nb, To>(n, incx, incy, batch_count)`, `To` of `to` bytes.
pub fn reduction(api64: bool, nb: i32, to: usize, n: i64, incx: i64, incy: i64, batch_count: i64) -> usize {
    // SAFETY: a computation on its arguments.
    unsafe { zlocm_rbq_reduction(i32::from(api64), nb, to, n, incx, incy, batch_count) }
}

/// `rocblas_single_pass_reduction_workspace_size<API_INT, ROCBLAS_IAMAX_NB, index_val_t>(n, batch_count)` of iamax
/// and iamin of real type `s`: `index_val_t` is `rocblas_index_value_t<S>` (a 32-bit index and the value) or, in
/// the `_64` API, `rocblas_index_64_value_t<S>` (a 64-bit index), each padded to its alignment.
pub fn iamax(api64: bool, s: u8, n: i64, batch_count: i64) -> usize {
    let value = bytes(s);
    let index = if api64 { 8 } else { 4 };
    let to = (index + value).next_multiple_of(index.max(value));
    // SAFETY: a computation on its arguments.
    unsafe { zlocm_rbq_single_pass(i32::from(api64), IAMAX_NB, to, n, batch_count) }
}

/// What the rocBLAS function `name` answers in a device memory size query, given its arguments `args` (rocBLAS's
/// values). tpsv_strided_batched answers `rocblas_status_size_unchanged` as tpsv and tpsv_batched do (rocBLAS's lacks
/// their `RETURN_ZERO_DEVICE_MEMORY_SIZE_IF_QUERIED` and solves in a size query).
pub fn report(h: &mut Handle, name: &str, args: &[(&str, Value)]) -> Option<rocblas_status> {
    let Some(c) = parse(name) else { return Some(rocblas_status_size_unchanged) };
    let a = Args(args);
    let n = a.int(&["n"]).unwrap_or(0);
    let bc = a.batch_count();
    let batched = c.batch != Batch::One;
    // The reductions' "no work" (`n <= 0 || incx <= 0`, and `batch_count <= 0` when batched).
    let empty = |incx: bool| n <= 0 || (incx && a.int(&["incx"]).unwrap_or(0) <= 0) || (batched && bc <= 0);
    let set = |h: &mut Handle, sizes: &[usize]| Some(h.set_optimal(sizes));
    match (c.family, c.ex) {
        // blas1/rocblas_{asum,nrm2}*_imp.hpp: To is real_t<Ti>.
        ("asum" | "nrm2", false) => {
            if empty(true) {
                return Some(rocblas_status_size_unchanged);
            }
            let incx = a.int(&["incx"])?;
            set(h, &[reduction(c.api64, REDUCTION_NB, bytes(real(c.t)), n, incx, incx, bc)])
        }
        // blas1/rocblas_iam{ax,in}*_imp.hpp.
        ("amax" | "amin", false) => {
            if empty(true) {
                return Some(rocblas_status_size_unchanged);
            }
            set(h, &[iamax(c.api64, real(c.t), n, bc)])
        }
        // blas1/rocblas_dot*_imp.hpp: NB ROCBLAS_DOT_NB * rocblas_dot_WIN<T>(), To T2 (float for bfdot).
        ("dot", false) => {
            if empty(false) {
                return Some(rocblas_status_size_unchanged);
            }
            let (incx, incy) = (a.int(&["incx"])?, a.int(&["incy"])?);
            let to = if c.t == b'b' { 4 } else { bytes(c.t) };
            set(h, &[reduction(c.api64, REDUCTION_NB * dot_win(bytes(c.t)), to, n, incx, incy, bc)])
        }
        // blas_ex/rocblas_{dot,nrm2}_{,strided_}batched_ex_imp.hpp (the unbatched ones are level1.rs's): To the
        // execution type.
        ("dot" | "nrm2", true) => {
            if empty(c.family == "nrm2") {
                return Some(rocblas_status_size_unchanged);
            }
            let incx = a.int(&["incx"])?;
            let incy = a.int(&["incy"]).unwrap_or(incx);
            let to = datatype_bytes(a.int(&["execution_type"])?);
            set(h, &[reduction(c.api64, REDUCTION_NB, to, n, incx, incy, bc)])
        }
        // blas2/rocblas_gemv*_imp.hpp: always set, Tex float for the mixed forms.
        ("gemv", false) => {
            let tex = if matches!(c.t, b'h' | b'b') { b's' } else { c.t };
            let trans = a.int(&["trans", "transA", "transa"])? as i32;
            let m = a.int(&["m"])?;
            // SAFETY: a computation on its arguments.
            set(h, &[unsafe { zlocm_rbq_gemv(i32::from(c.api64), tex, trans, m, n, bc) }])
        }
        // blas2/rocblas_{hemv,symv}*_imp.hpp: after rocblas_hemv_symv_arg_check.
        ("hemv" | "symv", false) => {
            if let Err(s) = argcheck::check(h, name, args) {
                return Some(s);
            }
            // SAFETY: a computation on its arguments.
            set(h, &[unsafe { zlocm_rbq_hemv_symv(c.t, n, bc) }])
        }
        // blas2/rocblas_tbmv*_imp.hpp: after rocblas_tbmv_arg_check and the check of A and x; the batched form also
        // an array of pointers.
        ("tbmv", false) => argcheck::check(h, name, args).err().or_else(|| {
            if a.ptr("A").is_some_and(|p| p.is_null()) || a.ptr("x").is_some_and(|p| p.is_null()) {
                return Some(rocblas_status_invalid_pointer);
            }
            let x = bytes(c.t) * n as usize * bc as usize;
            if c.batch == Batch::Batched { set(h, &[x, 8 * bc as usize]) } else { set(h, &[x]) }
        }),
        // blas2/rocblas_{trmv,tpmv,trsv}.hpp: in their argument checks, after the sizes' and before the pointers'.
        ("trmv" | "tpmv" | "trsv", false) => argcheck::check(h, name, args).err().or_else(|| {
            let size = if c.family == "trsv" { 4 * bc as usize } else { bytes(c.t) * n as usize * bc as usize };
            set(h, &[size])
        }),
        // blas3/rocblas_{syrk,herk}*_imp.hpp: the GEMM-only algorithm's workspace, where rocBLAS takes it.
        ("syrk" | "herk", false) => {
            let k = a.int(&["k"])?;
            let mut size = 0;
            // SAFETY: writes `size`.
            if unsafe { zlocm_rbq_syrk(c.t, n, k, bc, &mut size) } {
                if n == 0 {
                    return Some(rocblas_status_size_unchanged);
                }
                return set(h, &[size]);
            }
            Some(rocblas_status_size_unchanged)
        }
        _ => Some(rocblas_status_size_unchanged),
    }
}

/// In a device memory size query, what the function `name` answers ([`report`]); `None` outside one.
pub fn answer(h: &mut Handle, name: &str, args: &[(&str, Value)]) -> Option<rocblas_status> {
    if !h.query {
        return None;
    }
    report(h, name, args)
}
