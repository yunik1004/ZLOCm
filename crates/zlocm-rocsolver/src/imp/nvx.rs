//! cuSOLVER's routines on one problem at device addresses, on the run's stream: the 64-bit (X) API where it has the
//! routine, else the typed one. `info` is a device `int`; cuSOLVER's workspaces come from `Run::nvbuf`.

use super::common::Re;
use crate::Status;
use crate::arg::Elem;
use crate::nv::{self, cusolver, name};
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

/// cusolverEigMode_t.
fn jobz(vectors: bool) -> i32 {
    vectors as i32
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
            if h.host.len() < host.max(16) {
                h.host.resize(host.max(16), 0);
            }
            let hp = h.host.as_mut_ptr() as P;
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

/// Eigenvalues (ascending, into w) and optionally eigenvectors (into A) of the Hermitian A.
pub fn syevd<T: Elem>(
    run: &mut Run,
    vectors: bool,
    upper: bool,
    n: i64,
    a: u64,
    lda: i64,
    w: u64,
    info: u64,
) -> Result<(), Status> {
    let (c, r) = (T::CUDA, rtype::<T>());
    let (j, u) = (jobz(vectors), fill(upper));
    xcall!(run, "cusolverDnXsyevd",
        [j => i32, u => i32, n => i64, c => u32, vp(a) => P, lda => i64, r => u32, vp(w) => P, c => u32],
        [j => i32, u => i32, n => i64, c => u32, vp(a) => P, lda => i64, r => u32, vp(w) => P, c => u32],
        [vp(info) => P])
}

/// `syevd` of `batch` matrices n x n, lda = n, contiguous (A and w), with `batch` infos.
pub fn syev_batched<T: Elem>(
    run: &mut Run,
    vectors: bool,
    upper: bool,
    n: i64,
    a: u64,
    w: u64,
    info: u64,
    batch: i64,
) -> Result<(), Status> {
    let (c, r) = (T::CUDA, rtype::<T>());
    let (j, u) = (jobz(vectors), fill(upper));
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let (mut dev, mut host) = (0usize, 0usize);
        crate::nv!(s, "cusolverDnXsyevBatched_bufferSize", h.dn => P, h.params => P, j => i32, u => i32, n => i64,
            c => u32, vp(a) => P, n => i64, r => u32, vp(w) => P, c => u32, &mut dev => *mut usize,
            &mut host => *mut usize, batch => i64);
        let buf = run.nvbuf(dev.max(16))?;
        if h.host.len() < host.max(16) {
            h.host.resize(host.max(16), 0);
        }
        let hp = h.host.as_mut_ptr() as P;
        crate::nv!(s, "cusolverDnXsyevBatched", h.dn => P, h.params => P, j => i32, u => i32, n => i64, c => u32,
            vp(a) => P, n => i64, r => u32, vp(w) => P, c => u32, vp(buf) => P, dev => usize, hp => P,
            host => usize, vp(info) => P, batch => i64);
        Ok(())
    })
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

/// cusolverEigRange_t of a rocblas_erange: all, value (vl, vu], index il..iu.
pub fn range(erange: u32) -> i32 {
    match erange {
        232 => 1003,
        233 => 1002,
        _ => 1001,
    }
}

/// The selected eigenpairs of the Hermitian A (`syevdx` / `heevdx`): their number into `meig` (host), values into
/// w, vectors into the first columns of A.
pub fn syevdx<T: Elem>(
    run: &mut Run,
    vectors: bool,
    erange: u32,
    upper: bool,
    n: i64,
    a: u64,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    meig: &mut i32,
    w: u64,
    info: u64,
) -> Result<(), Status> {
    let (j, rg, u) = (jobz(vectors), range(erange), fill(upper));
    let (n, lda, il, iu) = (n as i32, lda as i32, il as i32, iu as i32);
    let mp = meig as *mut i32;
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let mut lwork = 0i32;
        crate::nv!(s, format!("{}_bufferSize", name::<T>("cusolverDn", "syevdx", "heevdx")), h.dn => P, j => i32,
            rg => i32, u => i32, n => i32, vp(a) => P, lda => i32, vl => Re<T>, vu => Re<T>, il => i32, iu => i32,
            mp => *mut i32, vp(w) => P, &mut lwork => *mut i32);
        let buf = run.nvbuf((lwork.max(1) as usize) * size_of::<T>())?;
        crate::nv!(s, name::<T>("cusolverDn", "syevdx", "heevdx"), h.dn => P, j => i32, rg => i32, u => i32, n => i32,
            vp(a) => P, lda => i32, vl => Re<T>, vu => Re<T>, il => i32, iu => i32, mp => *mut i32, vp(w) => P,
            vp(buf) => P, lwork => i32, vp(info) => P);
        Ok(())
    })
}

/// The generalized Hermitian-definite eigenproblem (itype 1 A x = l B x, 2 A B x = l x, 3 B A x = l x): values
/// into w, vectors into A, B's Cholesky factor into B.
pub fn sygvd<T: Elem>(
    run: &mut Run,
    itype: i32,
    vectors: bool,
    upper: bool,
    n: i64,
    a: u64,
    lda: i64,
    b: u64,
    ldb: i64,
    w: u64,
    info: u64,
) -> Result<(), Status> {
    let (j, u) = (jobz(vectors), fill(upper));
    let (n, lda, ldb) = (n as i32, lda as i32, ldb as i32);
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let mut lwork = 0i32;
        let f = name::<T>("cusolverDn", "sygvd", "hegvd");
        crate::nv!(s, format!("{f}_bufferSize"), h.dn => P, itype => i32, j => i32, u => i32, n => i32, vp(a) => P,
            lda => i32, vp(b) => P, ldb => i32, vp(w) => P, &mut lwork => *mut i32);
        let buf = run.nvbuf((lwork.max(1) as usize) * size_of::<T>())?;
        crate::nv!(s, f, h.dn => P, itype => i32, j => i32, u => i32, n => i32, vp(a) => P, lda => i32, vp(b) => P,
            ldb => i32, vp(w) => P, vp(buf) => P, lwork => i32, vp(info) => P);
        Ok(())
    })
}

/// `sygvd` of the selected eigenpairs (their number into `meig`, host).
pub fn sygvdx<T: Elem>(
    run: &mut Run,
    itype: i32,
    vectors: bool,
    erange: u32,
    upper: bool,
    n: i64,
    a: u64,
    lda: i64,
    b: u64,
    ldb: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    meig: &mut i32,
    w: u64,
    info: u64,
) -> Result<(), Status> {
    let (j, rg, u) = (jobz(vectors), range(erange), fill(upper));
    let (n, lda, ldb, il, iu) = (n as i32, lda as i32, ldb as i32, il as i32, iu as i32);
    let mp = meig as *mut i32;
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let mut lwork = 0i32;
        let f = name::<T>("cusolverDn", "sygvdx", "hegvdx");
        crate::nv!(s, format!("{f}_bufferSize"), h.dn => P, itype => i32, j => i32, rg => i32, u => i32, n => i32,
            vp(a) => P, lda => i32, vp(b) => P, ldb => i32, vl => Re<T>, vu => Re<T>, il => i32, iu => i32,
            mp => *mut i32, vp(w) => P, &mut lwork => *mut i32);
        let buf = run.nvbuf((lwork.max(1) as usize) * size_of::<T>())?;
        crate::nv!(s, f, h.dn => P, itype => i32, j => i32, rg => i32, u => i32, n => i32, vp(a) => P, lda => i32,
            vp(b) => P, ldb => i32, vl => Re<T>, vu => Re<T>, il => i32, iu => i32, mp => *mut i32, vp(w) => P,
            vp(buf) => P, lwork => i32, vp(info) => P);
        Ok(())
    })
}

/// What a Jacobi routine reports besides its results: the residual and the number of sweeps.
#[derive(Clone, Copy, Default, Debug)]
pub struct Jacobi {
    pub residual: f64,
    pub sweeps: i32,
}

/// cuSOLVER's Jacobi parameters (`syevjInfo_t` or `gesvdjInfo_t`, by `kind`: "Syevj" or "Gesvdj"), destroyed on
/// drop.
struct JInfo {
    p: P,
    kind: &'static str,
}

impl JInfo {
    fn new(kind: &'static str, tol: f64, max_sweeps: i32, sort: bool) -> Result<Self, Status> {
        let s = cusolver()?;
        let mut p: P = std::ptr::null_mut();
        crate::nv!(s, format!("cusolverDnCreate{kind}Info"), &mut p => *mut P);
        let j = JInfo { p, kind };
        let x = kind.to_lowercase();
        crate::nv!(s, format!("cusolverDnX{x}SetTolerance"), p => P, tol => f64);
        crate::nv!(s, format!("cusolverDnX{x}SetMaxSweeps"), p => P, max_sweeps => i32);
        crate::nv!(s, format!("cusolverDnX{x}SetSortEig"), p => P, sort as i32 => i32);
        Ok(j)
    }

    /// The results of the last call with these parameters (after the stream's work).
    fn results(&self, run: &Run, dn: P) -> Result<Jacobi, Status> {
        run.sync()?;
        let s = cusolver()?;
        let x = self.kind.to_lowercase();
        let mut r = Jacobi::default();
        crate::nv!(s, format!("cusolverDnX{x}GetSweeps"), dn => P, self.p => P, &mut r.sweeps => *mut i32);
        crate::nv!(s, format!("cusolverDnX{x}GetResidual"), dn => P, self.p => P, &mut r.residual => *mut f64);
        Ok(r)
    }
}

impl Drop for JInfo {
    fn drop(&mut self) {
        if let Ok(s) = cusolver()
            && let Ok(a) = s.addr(&format!("cusolverDnDestroy{}Info", self.kind))
        {
            // SAFETY: cuSOLVER's destructor of the parameters it created.
            let f: unsafe extern "C" fn(P) -> i32 = unsafe { std::mem::transmute(a) };
            unsafe { f(self.p) };
        }
    }
}

/// Jacobi eigenvalues (sorted when `sort`) and optionally vectors (into A) of the Hermitian A.
pub fn syevj<T: Elem>(
    run: &mut Run,
    vectors: bool,
    upper: bool,
    n: i64,
    a: u64,
    lda: i64,
    w: u64,
    info: u64,
    tol: f64,
    max_sweeps: i32,
    sort: bool,
) -> Result<Jacobi, Status> {
    let (j, u) = (jobz(vectors), fill(upper));
    let (n, lda) = (n as i32, lda as i32);
    let ji = JInfo::new("Syevj", tol, max_sweeps, sort)?;
    let p = ji.p;
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let mut lwork = 0i32;
        let f = name::<T>("cusolverDn", "syevj", "heevj");
        crate::nv!(s, format!("{f}_bufferSize"), h.dn => P, j => i32, u => i32, n => i32, vp(a) => P, lda => i32,
            vp(w) => P, &mut lwork => *mut i32, p => P);
        let buf = run.nvbuf((lwork.max(1) as usize) * size_of::<T>())?;
        crate::nv!(s, f, h.dn => P, j => i32, u => i32, n => i32, vp(a) => P, lda => i32, vp(w) => P, vp(buf) => P,
            lwork => i32, vp(info) => P, p => P);
        ji.results(run, h.dn)
    })
}

/// Jacobi `sygvd`.
pub fn sygvj<T: Elem>(
    run: &mut Run,
    itype: i32,
    vectors: bool,
    upper: bool,
    n: i64,
    a: u64,
    lda: i64,
    b: u64,
    ldb: i64,
    w: u64,
    info: u64,
    tol: f64,
    max_sweeps: i32,
) -> Result<Jacobi, Status> {
    let (j, u) = (jobz(vectors), fill(upper));
    let (n, lda, ldb) = (n as i32, lda as i32, ldb as i32);
    let ji = JInfo::new("Syevj", tol, max_sweeps, true)?;
    let p = ji.p;
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let mut lwork = 0i32;
        let f = name::<T>("cusolverDn", "sygvj", "hegvj");
        crate::nv!(s, format!("{f}_bufferSize"), h.dn => P, itype => i32, j => i32, u => i32, n => i32, vp(a) => P,
            lda => i32, vp(b) => P, ldb => i32, vp(w) => P, &mut lwork => *mut i32, p => P);
        let buf = run.nvbuf((lwork.max(1) as usize) * size_of::<T>())?;
        crate::nv!(s, f, h.dn => P, itype => i32, j => i32, u => i32, n => i32, vp(a) => P, lda => i32, vp(b) => P,
            ldb => i32, vp(w) => P, vp(buf) => P, lwork => i32, vp(info) => P, p => P);
        ji.results(run, h.dn)
    })
}

/// Jacobi SVD of the m x n A: s (descending), U (m x m, or m x min(m, n) when `econ`) and V (not transposed;
/// n x n or n x min).
pub fn gesvdj<T: Elem>(
    run: &mut Run,
    econ: bool,
    m: i64,
    n: i64,
    a: u64,
    lda: i64,
    s_: u64,
    u: u64,
    ldu: i64,
    v: u64,
    ldv: i64,
    info: u64,
    tol: f64,
    max_sweeps: i32,
) -> Result<Jacobi, Status> {
    let (m, n, lda, ldu, ldv) = (m as i32, n as i32, lda as i32, ldu as i32, ldv as i32);
    let ji = JInfo::new("Gesvdj", tol, max_sweeps, true)?;
    let p = ji.p;
    nv::with(run.stream, |h| {
        let s = cusolver()?;
        let mut lwork = 0i32;
        let f = name::<T>("cusolverDn", "gesvdj", "gesvdj");
        crate::nv!(s, format!("{f}_bufferSize"), h.dn => P, 1i32 => i32, econ as i32 => i32, m => i32, n => i32,
            vp(a) => P, lda => i32, vp(s_) => P, vp(u) => P, ldu => i32, vp(v) => P, ldv => i32,
            &mut lwork => *mut i32, p => P);
        let buf = run.nvbuf((lwork.max(1) as usize) * size_of::<T>())?;
        crate::nv!(s, f, h.dn => P, 1i32 => i32, econ as i32 => i32, m => i32, n => i32, vp(a) => P, lda => i32,
            vp(s_) => P, vp(u) => P, ldu => i32, vp(v) => P, ldv => i32, vp(buf) => P, lwork => i32,
            vp(info) => P, p => P);
        ji.results(run, h.dn)
    })
}
