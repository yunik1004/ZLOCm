//! hipSOLVER's 64-bit dense API (`hipsolverDnXgetrf` and the others, with their parameter objects) on cuSOLVER's of
//! the same names. Its workspaces are optional, as the regular API's: without one large enough the function takes
//! memory of its own.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::dense::{fill, op_of};
use crate::handle::{Dn, Scratch, get};
use crate::nv::{self, check, cusolver};
use std::ffi::{c_int, c_void};
use zlocm_solver_sys::hipDataType::*;
use zlocm_solver_sys::hipsolverAlgMode_t::*;
use zlocm_solver_sys::hipsolverDnFunction_t::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

pub unsafe fn hipsolverDnCreateParams(params: *mut hipsolverDnParams_t) -> hipsolverStatus_t::Type {
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: cuSOLVER writes the new object.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnCreateParams)(params.cast()) })
}

pub unsafe fn hipsolverDnDestroyParams(params: hipsolverDnParams_t) -> hipsolverStatus_t::Type {
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: an object hipsolverDnCreateParams made.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnDestroyParams)(params) })
}

pub unsafe fn hipsolverDnSetAdvOptions(
    params: hipsolverDnParams_t,
    func: hipsolverDnFunction_t::Type,
    alg: hipsolverAlgMode_t::Type,
) -> hipsolverStatus_t::Type {
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let func = match func {
        HIPSOLVERDN_GETRF => 0,
        _ => return HIPSOLVER_STATUS_INVALID_ENUM,
    };
    let alg = match alg {
        HIPSOLVER_ALG_0 => 0,
        HIPSOLVER_ALG_1 => 1,
        _ => return HIPSOLVER_STATUS_INVALID_ENUM,
    };
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnSetAdvOptions)(params, func, alg) })
}

/// The handle, after checking the parameter object (hipSOLVER requires one).
fn prepare(handle: hipsolverDnHandle_t, params: hipsolverDnParams_t) -> Result<Dn, u32> {
    let h = get(handle)?;
    if params.is_null() {
        return Err(HIPSOLVER_STATUS_INVALID_VALUE);
    }
    Ok(h)
}

/// The device and host workspaces to give cuSOLVER for the sizes it asked: the caller's where they are large
/// enough, else memory of zlocm's (kept by the last two values; a host workspace of zlocm's is kept until the
/// stream has used it).
struct Workspaces {
    device: *mut c_void,
    host: *mut c_void,
    _scratch: Option<Scratch>,
    own_host: Option<(Vec<u8>, zlocm_cuda::CUstream)>,
}

impl Workspaces {
    fn new(
        h: &Dn,
        device: *mut c_void,
        has: usize,
        needs: usize,
        host: *mut c_void,
        hhas: usize,
        hneeds: usize,
    ) -> Result<Self, u32> {
        let (device, scratch) = if !device.is_null() && has >= needs {
            (device, None)
        } else {
            let s = Scratch::new(needs, h.stream())?;
            (s.ptr(), Some(s))
        };
        let (host, own_host) = if hneeds == 0 || (!host.is_null() && hhas >= hneeds) {
            (host, None)
        } else {
            let mut v = vec![0u8; hneeds];
            (v.as_mut_ptr().cast(), Some((v, h.stream())))
        };
        Ok(Self { device, host, _scratch: scratch, own_host })
    }
}

impl Drop for Workspaces {
    fn drop(&mut self) {
        if let Some((_, stream)) = &self.own_host
            && let Ok(d) = zlocm_cuda::driver()
        {
            // SAFETY: waits for the work that may read the host workspace before it is freed.
            unsafe { (d.cuStreamSynchronize)(*stream) };
        }
    }
}

/// Whether `t` is a complex `hipDataType`.
fn complex(t: u32) -> bool {
    matches!(t, HIP_C_32F | HIP_C_64F | HIP_C_16F | HIP_C_8I | HIP_C_16BF)
}

pub unsafe fn hipsolverDnXgeqrf_bufferSize(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: hipDataType::Type,
    A: *const c_void,
    lda: i64,
    dataTypeTau: hipDataType::Type,
    tau: *const c_void,
    computeType: hipDataType::Type,
    lworkOnDevice: *mut usize,
    lworkOnHost: *mut usize,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    // SAFETY: cuSOLVER writes the sizes.
    nv::status(unsafe {
        (s.cusolverDnXgeqrf_bufferSize)(
            h.dn(),
            params,
            m,
            n,
            dataTypeA,
            A,
            lda,
            dataTypeTau,
            tau,
            computeType,
            lworkOnDevice,
            lworkOnHost,
        )
    })
}

pub unsafe fn hipsolverDnXgeqrf(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: hipDataType::Type,
    A: *mut c_void,
    lda: i64,
    dataTypeTau: hipDataType::Type,
    tau: *mut c_void,
    computeType: hipDataType::Type,
    workOnDevice: *mut c_void,
    lworkOnDevice: usize,
    workOnHost: *mut c_void,
    lworkOnHost: usize,
    devInfo: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    let (mut dev, mut host) = (0, 0);
    // SAFETY: cuSOLVER writes the sizes.
    or_return!(check(unsafe {
        (s.cusolverDnXgeqrf_bufferSize)(
            h.dn(),
            params,
            m,
            n,
            dataTypeA,
            A,
            lda,
            dataTypeTau,
            tau,
            computeType,
            &mut dev,
            &mut host,
        )
    }));
    let w = or_return!(Workspaces::new(&h, workOnDevice, lworkOnDevice, dev, workOnHost, lworkOnHost, host));
    // SAFETY: the caller's matrices, and workspaces of the sizes asked.
    nv::status(unsafe {
        (s.cusolverDnXgeqrf)(
            h.dn(),
            params,
            m,
            n,
            dataTypeA,
            A,
            lda,
            dataTypeTau,
            tau,
            computeType,
            w.device,
            dev,
            w.host,
            host,
            devInfo,
        )
    })
}

pub unsafe fn hipsolverDnXgetrf_bufferSize(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: hipDataType::Type,
    A: *const c_void,
    lda: i64,
    computeType: hipDataType::Type,
    lworkOnDevice: *mut usize,
    lworkOnHost: *mut usize,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    // SAFETY: cuSOLVER writes the sizes.
    nv::status(unsafe {
        (s.cusolverDnXgetrf_bufferSize)(
            h.dn(),
            params,
            m,
            n,
            dataTypeA,
            A,
            lda,
            computeType,
            lworkOnDevice,
            lworkOnHost,
        )
    })
}

pub unsafe fn hipsolverDnXgetrf(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: hipDataType::Type,
    A: *mut c_void,
    lda: i64,
    devIpiv: *mut i64,
    computeType: hipDataType::Type,
    workOnDevice: *mut c_void,
    lworkOnDevice: usize,
    workOnHost: *mut c_void,
    lworkOnHost: usize,
    devInfo: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    let (mut dev, mut host) = (0, 0);
    // SAFETY: cuSOLVER writes the sizes.
    or_return!(check(unsafe {
        (s.cusolverDnXgetrf_bufferSize)(h.dn(), params, m, n, dataTypeA, A, lda, computeType, &mut dev, &mut host)
    }));
    let w = or_return!(Workspaces::new(&h, workOnDevice, lworkOnDevice, dev, workOnHost, lworkOnHost, host));
    // SAFETY: the caller's matrix and pivots, and workspaces of the sizes asked.
    nv::status(unsafe {
        (s.cusolverDnXgetrf)(
            h.dn(),
            params,
            m,
            n,
            dataTypeA,
            A,
            lda,
            devIpiv,
            computeType,
            w.device,
            dev,
            w.host,
            host,
            devInfo,
        )
    })
}

pub unsafe fn hipsolverDnXgetrs(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    trans: hipsolverOperation_t,
    n: i64,
    nrhs: i64,
    dataTypeA: hipDataType::Type,
    A: *const c_void,
    lda: i64,
    devIpiv: *const i64,
    dataTypeB: hipDataType::Type,
    B: *mut c_void,
    ldb: i64,
    devInfo: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    let t = or_return!(op_of(trans, complex(dataTypeA)));
    // SAFETY: the caller's matrices and pivots.
    nv::status(unsafe {
        (s.cusolverDnXgetrs)(h.dn(), params, t, n, nrhs, dataTypeA, A, lda, devIpiv, dataTypeB, B, ldb, devInfo)
    })
}

pub unsafe fn hipsolverDnXpotrf_bufferSize(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    uplo: hipsolverFillMode_t,
    n: i64,
    dataTypeA: hipDataType::Type,
    A: *const c_void,
    lda: i64,
    computeType: hipDataType::Type,
    lworkOnDevice: *mut usize,
    lworkOnHost: *mut usize,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    let u = or_return!(fill(uplo));
    // SAFETY: cuSOLVER writes the sizes.
    nv::status(unsafe {
        (s.cusolverDnXpotrf_bufferSize)(
            h.dn(),
            params,
            u,
            n,
            dataTypeA,
            A,
            lda,
            computeType,
            lworkOnDevice,
            lworkOnHost,
        )
    })
}

pub unsafe fn hipsolverDnXpotrf(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    uplo: hipsolverFillMode_t,
    n: i64,
    dataTypeA: hipDataType::Type,
    A: *mut c_void,
    lda: i64,
    computeType: hipDataType::Type,
    workOnDevice: *mut c_void,
    lworkOnDevice: usize,
    workOnHost: *mut c_void,
    lworkOnHost: usize,
    info: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    let u = or_return!(fill(uplo));
    let (mut dev, mut host) = (0, 0);
    // SAFETY: cuSOLVER writes the sizes.
    or_return!(check(unsafe {
        (s.cusolverDnXpotrf_bufferSize)(h.dn(), params, u, n, dataTypeA, A, lda, computeType, &mut dev, &mut host)
    }));
    let w = or_return!(Workspaces::new(&h, workOnDevice, lworkOnDevice, dev, workOnHost, lworkOnHost, host));
    // SAFETY: the caller's matrix, and workspaces of the sizes asked.
    nv::status(unsafe {
        (s.cusolverDnXpotrf)(h.dn(), params, u, n, dataTypeA, A, lda, computeType, w.device, dev, w.host, host, info)
    })
}

pub unsafe fn hipsolverDnXpotrs(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    uplo: hipsolverFillMode_t,
    n: i64,
    nrhs: i64,
    dataTypeA: hipDataType::Type,
    A: *const c_void,
    lda: i64,
    dataTypeB: hipDataType::Type,
    B: *mut c_void,
    ldb: i64,
    info: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(prepare(handle, params));
    let s = or_return!(cusolver());
    let u = or_return!(fill(uplo));
    // SAFETY: the caller's matrices.
    nv::status(unsafe { (s.cusolverDnXpotrs)(h.dn(), params, u, n, nrhs, dataTypeA, A, lda, dataTypeB, B, ldb, info) })
}
