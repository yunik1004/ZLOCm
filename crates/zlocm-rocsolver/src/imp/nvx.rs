//! cuSOLVER's routines on one problem at device addresses, on the run's stream: the 64-bit (X) API where it has the
//! routine, else the typed one. `info` is a device `int`; cuSOLVER's workspaces come from `Run::nvbuf`.

use super::common::Re;
use crate::Status;
use crate::arg::Elem;
use crate::nv::{self, cusolver};
use crate::run::Run;
use std::ffi::c_void;

type P = *mut c_void;

fn vp(a: u64) -> P {
    a as P
}

/// cublasFillMode_t.
fn fill(upper: bool) -> i32 {
    upper as i32
}

/// The cudaDataType of the real type of T.
fn rtype<T: Elem>() -> u32 {
    <Re<T> as Elem>::CUDA
}

/// A call of the 64-bit API: `NAME_bufferSize(handle, params, BS..., &dev, &host)`, then
/// `NAME(handle, params, ARGS..., dev buffer, dev, host buffer, host, TAIL...)`.
macro_rules! xcall {
    ($run:expr, $name:literal, [$($a:expr => $t:ty),*], [$($b:expr => $u:ty),*], [$($c:expr => $v:ty),*]) => {{
        let run: &mut Run = $run;
        nv::with(run.stream, |h| {
            let s = cusolver()?;
            let (mut dev, mut host) = (0usize, 0usize);
            crate::nv!(s, concat!($name, "_bufferSize"), h.dn => P, h.params => P, $($a => $t,)* &mut dev => *mut usize,
                &mut host => *mut usize);
            let buf = run.nvbuf(dev.max(16))?;
            let hp = nv::host_ws(run.stream, host)? as P;
            crate::nv!(s, $name, h.dn => P, h.params => P, $($b => $u,)* vp(buf) => P, dev => usize, hp => P,
                host => usize, $($c => $v),*);
            Ok(())
        })
    }};
}

/// LU with partial pivoting (ipiv: int64; 0 for none).
pub fn getrf<T: Elem>(run: &mut Run, m: i64, n: i64, a: u64, lda: i64, ipiv: u64, info: u64) -> Result<(), Status> {
    let c = T::CUDA;
    xcall!(run, "cusolverDnXgetrf",
        [m => i64, n => i64, c => u32, vp(a) => P, lda => i64, c => u32],
        [m => i64, n => i64, c => u32, vp(a) => P, lda => i64, vp(ipiv) => P, c => u32],
        [vp(info) => P])
}

/// Solves op(A) X = B with getrf's factors (op: 0 N, 1 T, 2 C).
pub fn getrs<T: Elem>(
    run: &mut Run,
    op: i32,
    n: i64,
    nrhs: i64,
    a: u64,
    lda: i64,
    ipiv: u64,
    b: u64,
    ldb: i64,
    info: u64,
) -> Result<(), Status> {
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        crate::nv!(s, "cusolverDnXgetrs", h.dn => P, h.params => P, op => i32, n => i64, nrhs => i64, T::CUDA => u32,
            vp(a) => P, lda => i64, vp(ipiv) => P, T::CUDA => u32, vp(b) => P, ldb => i64, vp(info) => P);
        Ok(())
    })
}

/// Cholesky factorization.
pub fn potrf<T: Elem>(run: &mut Run, upper: bool, n: i64, a: u64, lda: i64, info: u64) -> Result<(), Status> {
    let c = T::CUDA;
    xcall!(run, "cusolverDnXpotrf",
        [fill(upper) => i32, n => i64, c => u32, vp(a) => P, lda => i64, c => u32],
        [fill(upper) => i32, n => i64, c => u32, vp(a) => P, lda => i64, c => u32],
        [vp(info) => P])
}

/// Solves A X = B with potrf's factor.
pub fn potrs<T: Elem>(
    run: &mut Run,
    upper: bool,
    n: i64,
    nrhs: i64,
    a: u64,
    lda: i64,
    b: u64,
    ldb: i64,
    info: u64,
) -> Result<(), Status> {
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        crate::nv!(s, "cusolverDnXpotrs", h.dn => P, h.params => P, fill(upper) => i32, n => i64, nrhs => i64,
            T::CUDA => u32, vp(a) => P, lda => i64, T::CUDA => u32, vp(b) => P, ldb => i64, vp(info) => P);
        Ok(())
    })
}

/// QR factorization.
pub fn geqrf<T: Elem>(run: &mut Run, m: i64, n: i64, a: u64, lda: i64, tau: u64, info: u64) -> Result<(), Status> {
    let c = T::CUDA;
    xcall!(run, "cusolverDnXgeqrf",
        [m => i64, n => i64, c => u32, vp(a) => P, lda => i64, c => u32, vp(tau) => P, c => u32],
        [m => i64, n => i64, c => u32, vp(a) => P, lda => i64, c => u32, vp(tau) => P, c => u32],
        [vp(info) => P])
}

/// The SVD of the m x n A (m >= n): s, U (jobu 'A', 'S' or 'N') and V^H (jobvt likewise); A is destroyed.
pub fn gesvd<T: Elem>(
    run: &mut Run,
    jobu: u8,
    jobvt: u8,
    m: i64,
    n: i64,
    a: u64,
    lda: i64,
    s: u64,
    u: u64,
    ldu: i64,
    vt: u64,
    ldvt: i64,
    info: u64,
) -> Result<(), Status> {
    let (c, r) = (T::CUDA, rtype::<T>());
    let (ju, jv) = (jobu as i8, jobvt as i8);
    xcall!(run, "cusolverDnXgesvd",
        [ju => i8, jv => i8, m => i64, n => i64, c => u32, vp(a) => P, lda => i64, r => u32, vp(s) => P, c => u32,
         vp(u) => P, ldu => i64, c => u32, vp(vt) => P, ldvt => i64, c => u32],
        [ju => i8, jv => i8, m => i64, n => i64, c => u32, vp(a) => P, lda => i64, r => u32, vp(s) => P, c => u32,
         vp(u) => P, ldu => i64, c => u32, vp(vt) => P, ldvt => i64, c => u32],
        [vp(info) => P])
}
