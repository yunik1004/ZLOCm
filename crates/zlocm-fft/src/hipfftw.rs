//! libhipfftw's functions (`hipfftw.h`): FFTW's basic interface over `transform`, as ROCm's hipFFTW builds it on
//! rocFFT (`library/src/amd_detail/hipfftw.cpp`). A plan is made for the buffers it is given and their placement;
//! host data (pageable or page-locked) is staged through device buffers the plan allocates, device and managed data
//! are used where they are, and an execution involving host memory returns once complete. Failures return a null
//! plan or nothing, described on stderr when `HIPFFTW_LOG_EXCEPTIONS` is a positive number. `fftw_malloc` gives
//! page-locked host memory up to `HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC` bytes, then pageable memory up to
//! `HIPFFTW_BYTE_SIZE_LIMIT_PAGEABLE_HOST_ALLOC`. The planning-effort flags, time limit, cost, flop counts and
//! plan printing do nothing, as in hipFFTW.

#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::device::{self, Memory};
use crate::transform::{Description, ExecInfo, Plan};
use std::collections::HashMap;
use std::ffi::{c_int, c_uint, c_void};
use std::sync::Mutex;
use zlocm_fft_sys::rocfft_array_type_e::*;
use zlocm_fft_sys::rocfft_precision_e::*;
use zlocm_fft_sys::rocfft_result_placement_e::*;
use zlocm_fft_sys::rocfft_transform_type_e::*;
use zlocm_fft_sys::*;

library_entry!(crate::entry::Fftw);

unsafe extern "C" {
    fn aligned_alloc(alignment: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

/// Why a hipFFTW call failed, in hipFFTW's words.
enum Error {
    InvalidArg(&'static str),
    Unsupported(&'static str),
    Rocfft(&'static str),
    Alloc(&'static str),
    Runtime(&'static str),
}

/// The value of the environment variable `name` as a byte count, else `default`.
fn env_bytes(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.trim().parse::<u64>().ok()).map_or(default, |v| v as usize)
}

/// Logs `e` for `function` when `HIPFFTW_LOG_EXCEPTIONS` asks.
fn report(function: &str, e: Error) {
    if env_bytes("HIPFFTW_LOG_EXCEPTIONS", 0) == 0 {
        return;
    }
    let text = match e {
        Error::InvalidArg(m) => format!("Invalid argument reported by {function}. Details: {m}"),
        Error::Unsupported(m) => format!("Unsupported usage reported by {function}. Details: {m}"),
        Error::Rocfft(m) => format!("A rocfft failure was detected and reported by {function}. Details: {m}"),
        Error::Alloc(m) => format!("A GPU allocation failure was detected and reported by {function}. Details: {m}"),
        Error::Runtime(m) => {
            format!("A hip-specific runtime error was detected and reported by {function}. Details: {m}")
        }
    };
    eprintln!("{text}");
}

/// A side's data: complex, or real.
fn elem_bytes(complex: bool, precision: u32) -> usize {
    (if precision == rocfft_precision_double { 8 } else { 4 }) * if complex { 2 } else { 1 }
}

/// The device buffers a plan stages host data (or preserved input) through, made when an execution first needs
/// them.
#[derive(Default)]
struct Staging {
    in_device: u64,
    out_device: u64,
}

/// `fftw_plan_s` and `fftwf_plan_s`. Executions of one plan from several threads (FFTW's new-array execute
/// functions are thread-safe on a shared plan) take the staging lock for the whole execution, so they share the
/// staging buffers and the work buffer in turn.
pub struct FftwPlan {
    plan: Plan,
    kind: u32,
    placement: u32,
    in_bytes: usize,
    out_bytes: usize,
    device: c_int,
    info: ExecInfo,
    work: u64,
    /// `FFTW_PRESERVE_INPUT` on a C2R plan out of place: device input is copied to the plan's buffer first, since
    /// cuFFT overwrites a C2R transform's input.
    preserve_input: bool,
    staging: Mutex<Staging>,
    creation_in: *mut c_void,
    creation_out: *mut c_void,
}

// SAFETY: the creation pointers are addresses the plan only hands to the device; the staging buffers are behind the
// lock.
unsafe impl Send for FftwPlan {}
// SAFETY: as above.
unsafe impl Sync for FftwPlan {}

impl Drop for FftwPlan {
    fn drop(&mut self) {
        let s = self.staging.get_mut().unwrap_or_else(|e| e.into_inner());
        for p in [self.work, s.in_device, s.out_device] {
            device::free(p);
        }
    }
}

/// How data at `p` reaches the plan's device: `true` when it must be copied (host memory).
fn needs_copy(p: *mut c_void, device: c_int) -> Result<bool, Error> {
    match device::memory(p) {
        Memory::Device(d) if d != device => Err(Error::InvalidArg(
            "if using registered data allocation for I/O, hipfftw requires them to be visible to the device used at \
             plan creation.",
        )),
        Memory::Device(_) | Memory::Managed => Ok(false),
        Memory::Unregistered | Memory::Host => Ok(true),
    }
}

fn host_accessible(p: *mut c_void) -> bool {
    !matches!(device::memory(p), Memory::Device(_))
}

impl FftwPlan {
    /// Allocates the device buffers an execution on `input` and `output` needs and `s` does not have yet.
    fn prepare(&self, s: &mut Staging, input: *mut c_void, output: *mut c_void) -> Result<(), Error> {
        let inplace = self.placement == rocfft_placement_inplace;
        if s.in_device != 0 && (inplace || s.out_device != 0) {
            return Ok(());
        }
        let alloc = |bytes| device::alloc(bytes).map_err(|_| Error::Alloc("device memory could not be allocated."));
        let _scope = device::Scope::enter(self.device).map_err(|_| Error::Runtime("the device could not be set."))?;
        if s.in_device == 0 && (self.preserve_input || needs_copy(input, self.device)?) {
            s.in_device = alloc(self.in_bytes)?;
        }
        if !inplace && s.out_device == 0 && needs_copy(output, self.device)? {
            s.out_device = alloc(self.out_bytes)?;
        }
        Ok(())
    }

    /// Runs the transform from `input` to `output`. It returns once the transform is done whenever host memory is
    /// involved, so the caller may reuse its host buffers, as FFTW's synchronous execution lets it (hipFFTW waits
    /// only for host-accessible output, which leaves an asynchronous copy from page-locked input in flight).
    fn execute(&self, input: *mut c_void, output: *mut c_void) -> Result<(), Error> {
        if input.is_null() || output.is_null() {
            return Err(Error::InvalidArg("nullptr(s) cannot be used for execution data pointers."));
        }
        let mut staging = self.staging.lock().unwrap_or_else(|e| e.into_inner());
        self.prepare(&mut staging, input, output)?;
        let _scope = device::Scope::enter(self.device).map_err(|_| Error::Runtime("the device could not be set."))?;
        let (copy_in, copy_out) = (needs_copy(input, self.device)?, needs_copy(output, self.device)?);
        let stream = std::ptr::null_mut();
        let mut i = input as u64;
        if copy_in || self.preserve_input {
            // SAFETY: the user's input of `in_bytes` and the plan's buffer of as many.
            unsafe { device::copy_async(staging.in_device, i, self.in_bytes, stream) }
                .map_err(|_| Error::Runtime("the input data could not be copied into the GPU input buffer."))?;
            i = staging.in_device;
        }
        let o = if self.placement == rocfft_placement_inplace {
            i
        } else if copy_out {
            staging.out_device
        } else {
            output as u64
        };
        // SAFETY: device buffers of the plan's layouts.
        unsafe { self.plan.execute(&[i], &[o], &self.info) }.map_err(|_| Error::Rocfft("the execution failed."))?;
        if copy_out {
            // SAFETY: the plan's buffer and the user's output of `out_bytes`.
            unsafe { device::copy_async(output as u64, o, self.out_bytes, stream) }
                .map_err(|_| Error::Runtime("the output data could not be copied from the GPU output buffer."))?;
        }
        if copy_in || host_accessible(input) || host_accessible(output) {
            device::synchronize(stream).map_err(|_| Error::Runtime("an event synchronization failed."))?;
        }
        Ok(())
    }
}

/// `hipfftw_plan_internal::init` for one transform of `n` (row-major) with hipFFTW's default layout.
fn create(
    kind: u32,
    precision: u32,
    n: &[c_int],
    input: *mut c_void,
    output: *mut c_void,
    flags: c_uint,
) -> Result<FftwPlan, Error> {
    let rank = n.len();
    let real = kind == rocfft_transform_type_real_forward || kind == rocfft_transform_type_real_inverse;
    // hipfftw_get_data_layout: packed strides, the real side of an in-place real transform padded.
    let mut lengths = vec![0usize; rank];
    let (mut istrides, mut ostrides) = (vec![0usize; rank], vec![0usize; rank]);
    let (mut ival, mut oval) = (1usize, 1usize);
    for d in (0..rank).rev() {
        if n[d] <= 0 {
            return Err(Error::InvalidArg("length(s) must be strictly positive."));
        }
        let len = n[d] as usize;
        lengths[d] = len;
        for input_side in [true, false] {
            let mut embed = len;
            if real && d == rank - 1 {
                if input_side == (kind == rocfft_transform_type_real_inverse) {
                    embed = len / 2 + 1;
                } else if input == output {
                    embed = 2 * (len / 2 + 1);
                }
            }
            let (strides, val) = if input_side { (&mut istrides, &mut ival) } else { (&mut ostrides, &mut oval) };
            strides[d] = *val;
            *val *= embed;
        }
    }
    const VALID: c_uint = FFTW_WISDOM_ONLY
        | FFTW_MEASURE
        | FFTW_DESTROY_INPUT
        | FFTW_UNALIGNED
        | FFTW_CONSERVE_MEMORY
        | FFTW_EXHAUSTIVE
        | FFTW_PRESERVE_INPUT
        | FFTW_PATIENT
        | FFTW_ESTIMATE;
    if flags & !VALID != 0 {
        return Err(Error::InvalidArg("flags are ill-defined."));
    }
    if (input.is_null() || output.is_null()) && flags & (FFTW_ESTIMATE | FFTW_WISDOM_ONLY) == 0 {
        return Err(Error::InvalidArg("input/output data pointer(s) cannot be nullptr(s) with the given flags."));
    }
    if flags & FFTW_WISDOM_ONLY != 0 {
        return Err(Error::Unsupported("FFTW_WISDOM_ONLY is not supported."));
    }
    if kind == rocfft_transform_type_real_inverse && rank > 1 && flags & FFTW_PRESERVE_INPUT != 0 {
        return Err(Error::Unsupported("FFTW_PRESERVE_INPUT is not supported for multi-dimensional C2R DFTs."));
    }
    let placement = if input == output { rocfft_placement_inplace } else { rocfft_placement_notinplace };
    let in_complex = !real || kind == rocfft_transform_type_real_inverse;
    let out_complex = !real || kind == rocfft_transform_type_real_forward;
    let (ie, oe) = (elem_bytes(in_complex, precision), elem_bytes(out_complex, precision));
    if placement == rocfft_placement_inplace {
        let compatible = (0..rank - 1).all(|d| lengths[d] == 1 || istrides[d] * ie == ostrides[d] * oe)
            && (lengths[rank - 1] == 1
                || if real {
                    istrides[rank - 1] == 1 && ostrides[rank - 1] == 1
                } else {
                    istrides[rank - 1] == ostrides[rank - 1]
                });
        if !compatible {
            return Err(Error::InvalidArg("data layout rejected for in-place configuration."));
        }
    }
    let (mut last_in, mut last_out) = (0, 0);
    for d in 0..rank {
        let li =
            if kind == rocfft_transform_type_real_inverse && d == rank - 1 { lengths[d] / 2 } else { lengths[d] - 1 };
        let lo =
            if kind == rocfft_transform_type_real_forward && d == rank - 1 { lengths[d] / 2 } else { lengths[d] - 1 };
        last_in += li * istrides[d];
        last_out += lo * ostrides[d];
    }
    let (mut in_bytes, mut out_bytes) = (ie * (last_in + 1), oe * (last_out + 1));
    if placement == rocfft_placement_inplace {
        in_bytes = in_bytes.max(out_bytes);
        out_bytes = in_bytes;
    }
    let array = |complex: bool, hermitian: bool| match (complex, hermitian) {
        (false, _) => rocfft_array_type_real,
        (true, true) => rocfft_array_type_hermitian_interleaved,
        (true, false) => rocfft_array_type_complex_interleaved,
    };
    let desc = Description {
        in_array: array(in_complex, real),
        out_array: array(out_complex, real),
        in_strides: istrides.iter().rev().copied().collect(),
        out_strides: ostrides.iter().rev().copied().collect(),
        ..Description::default()
    };
    let lengths_cm: Vec<usize> = lengths.iter().rev().copied().collect();
    let plan = Plan::create(placement, kind, precision, &lengths_cm, 1, Some(&desc))
        .map_err(|_| Error::Rocfft("an error was received from rocfft when creating the internal rocfft plan."))?;
    let device = plan.device;
    let _scope = device::Scope::enter(device).map_err(|_| Error::Runtime("the device could not be set."))?;
    let work_bytes = plan.work_bytes();
    let work = device::alloc(work_bytes).map_err(|_| Error::Alloc("device memory could not be allocated."))?;
    let info = ExecInfo { work, work_bytes, ..ExecInfo::default() };
    let p = FftwPlan {
        plan,
        kind,
        placement,
        in_bytes,
        out_bytes,
        device,
        info,
        work,
        preserve_input: kind == rocfft_transform_type_real_inverse
            && placement == rocfft_placement_notinplace
            && flags & FFTW_PRESERVE_INPUT != 0,
        staging: Mutex::new(Staging::default()),
        creation_in: input,
        creation_out: output,
    };
    {
        let mut s = p.staging.lock().unwrap_or_else(|e| e.into_inner());
        p.prepare(&mut s, input, output)?;
    }
    Ok(p)
}

/// A plan of `rank` lengths at `n`, or null (the failure reported for `function`).
///
/// # Safety
/// `n` holds `rank` lengths or is null.
#[allow(clippy::too_many_arguments)]
unsafe fn plan<T>(
    function: &str,
    kind: u32,
    precision: u32,
    rank: c_int,
    n: *const c_int,
    input: *mut c_void,
    output: *mut c_void,
    flags: c_uint,
) -> *mut T {
    let r = if rank <= 0 {
        Err(Error::InvalidArg("rank values must be strictly positive."))
    } else if rank > 3 {
        Err(Error::Unsupported("rank values larger than 3 are not supported."))
    } else if n.is_null() {
        Err(Error::InvalidArg("lengths argument must not be nullptr."))
    } else {
        // SAFETY: the caller's.
        create(kind, precision, unsafe { crate::rocfft::slice(n, rank as usize) }, input, output, flags)
    };
    match r {
        Ok(p) => Box::into_raw(Box::new(p)).cast(),
        Err(e) => {
            report(function, e);
            std::ptr::null_mut()
        }
    }
}

fn sign_kind(sign: c_int) -> Result<u32, Error> {
    match sign {
        -1 => Ok(rocfft_transform_type_complex_forward),
        1 => Ok(rocfft_transform_type_complex_inverse),
        _ => Err(Error::InvalidArg("sign values must be FFTW_FORWARD or FFTW_BACKWARD.")),
    }
}

/// A complex plan, or null.
///
/// # Safety
/// As `plan`'s.
#[allow(clippy::too_many_arguments)]
unsafe fn complex_plan<T>(
    function: &str,
    precision: u32,
    rank: c_int,
    n: *const c_int,
    input: *mut c_void,
    output: *mut c_void,
    sign: c_int,
    flags: c_uint,
) -> *mut T {
    match sign_kind(sign) {
        // SAFETY: the caller's.
        Ok(kind) => unsafe { plan(function, kind, precision, rank, n, input, output, flags) },
        Err(e) => {
            report(function, e);
            std::ptr::null_mut()
        }
    }
}

const D: u32 = rocfft_precision_double;
const S: u32 = rocfft_precision_single;
const R2C: u32 = rocfft_transform_type_real_forward;
const C2R: u32 = rocfft_transform_type_real_inverse;

pub unsafe fn fftw_plan_dft_1d(
    n: c_int,
    in_: *mut fftw_complex,
    out: *mut fftw_complex,
    sign: c_int,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: one length.
    unsafe { complex_plan("fftw_plan_dft_1d", D, 1, &n, in_.cast(), out.cast(), sign, flags) }
}

pub unsafe fn fftwf_plan_dft_1d(
    n: c_int,
    in_: *mut fftwf_complex,
    out: *mut fftwf_complex,
    sign: c_int,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: one length.
    unsafe { complex_plan("fftwf_plan_dft_1d", S, 1, &n, in_.cast(), out.cast(), sign, flags) }
}

pub unsafe fn fftw_plan_dft_2d(
    n0: c_int,
    n1: c_int,
    in_: *mut fftw_complex,
    out: *mut fftw_complex,
    sign: c_int,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: two lengths.
    unsafe { complex_plan("fftw_plan_dft_2d", D, 2, [n0, n1].as_ptr(), in_.cast(), out.cast(), sign, flags) }
}

pub unsafe fn fftwf_plan_dft_2d(
    n0: c_int,
    n1: c_int,
    in_: *mut fftwf_complex,
    out: *mut fftwf_complex,
    sign: c_int,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: two lengths.
    unsafe { complex_plan("fftwf_plan_dft_2d", S, 2, [n0, n1].as_ptr(), in_.cast(), out.cast(), sign, flags) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn fftw_plan_dft_3d(
    n0: c_int,
    n1: c_int,
    n2: c_int,
    in_: *mut fftw_complex,
    out: *mut fftw_complex,
    sign: c_int,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: three lengths.
    unsafe { complex_plan("fftw_plan_dft_3d", D, 3, [n0, n1, n2].as_ptr(), in_.cast(), out.cast(), sign, flags) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn fftwf_plan_dft_3d(
    n0: c_int,
    n1: c_int,
    n2: c_int,
    in_: *mut fftwf_complex,
    out: *mut fftwf_complex,
    sign: c_int,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: three lengths.
    unsafe { complex_plan("fftwf_plan_dft_3d", S, 3, [n0, n1, n2].as_ptr(), in_.cast(), out.cast(), sign, flags) }
}

pub unsafe fn fftw_plan_dft(
    rank: c_int,
    n: *const c_int,
    in_: *mut fftw_complex,
    out: *mut fftw_complex,
    sign: c_int,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: the caller's lengths.
    unsafe { complex_plan("fftw_plan_dft", D, rank, n, in_.cast(), out.cast(), sign, flags) }
}

pub unsafe fn fftwf_plan_dft(
    rank: c_int,
    n: *const c_int,
    in_: *mut fftwf_complex,
    out: *mut fftwf_complex,
    sign: c_int,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: the caller's lengths.
    unsafe { complex_plan("fftwf_plan_dft", S, rank, n, in_.cast(), out.cast(), sign, flags) }
}

pub unsafe fn fftw_plan_dft_r2c_1d(n: c_int, in_: *mut f64, out: *mut fftw_complex, flags: c_uint) -> fftw_plan {
    // SAFETY: one length.
    unsafe { plan("fftw_plan_dft_r2c_1d", R2C, D, 1, &n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_r2c_1d(n: c_int, in_: *mut f32, out: *mut fftwf_complex, flags: c_uint) -> fftwf_plan {
    // SAFETY: one length.
    unsafe { plan("fftwf_plan_dft_r2c_1d", R2C, S, 1, &n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_r2c_2d(
    n0: c_int,
    n1: c_int,
    in_: *mut f64,
    out: *mut fftw_complex,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: two lengths.
    unsafe { plan("fftw_plan_dft_r2c_2d", R2C, D, 2, [n0, n1].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_r2c_2d(
    n0: c_int,
    n1: c_int,
    in_: *mut f32,
    out: *mut fftwf_complex,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: two lengths.
    unsafe { plan("fftwf_plan_dft_r2c_2d", R2C, S, 2, [n0, n1].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_r2c_3d(
    n0: c_int,
    n1: c_int,
    n2: c_int,
    in_: *mut f64,
    out: *mut fftw_complex,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: three lengths.
    unsafe { plan("fftw_plan_dft_r2c_3d", R2C, D, 3, [n0, n1, n2].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_r2c_3d(
    n0: c_int,
    n1: c_int,
    n2: c_int,
    in_: *mut f32,
    out: *mut fftwf_complex,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: three lengths.
    unsafe { plan("fftwf_plan_dft_r2c_3d", R2C, S, 3, [n0, n1, n2].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_r2c(
    rank: c_int,
    n: *const c_int,
    in_: *mut f64,
    out: *mut fftw_complex,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: the caller's lengths.
    unsafe { plan("fftw_plan_dft_r2c", R2C, D, rank, n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_r2c(
    rank: c_int,
    n: *const c_int,
    in_: *mut f32,
    out: *mut fftwf_complex,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: the caller's lengths.
    unsafe { plan("fftwf_plan_dft_r2c", R2C, S, rank, n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_c2r_1d(n: c_int, in_: *mut fftw_complex, out: *mut f64, flags: c_uint) -> fftw_plan {
    // SAFETY: one length.
    unsafe { plan("fftw_plan_dft_c2r_1d", C2R, D, 1, &n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_c2r_1d(n: c_int, in_: *mut fftwf_complex, out: *mut f32, flags: c_uint) -> fftwf_plan {
    // SAFETY: one length.
    unsafe { plan("fftwf_plan_dft_c2r_1d", C2R, S, 1, &n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_c2r_2d(
    n0: c_int,
    n1: c_int,
    in_: *mut fftw_complex,
    out: *mut f64,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: two lengths.
    unsafe { plan("fftw_plan_dft_c2r_2d", C2R, D, 2, [n0, n1].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_c2r_2d(
    n0: c_int,
    n1: c_int,
    in_: *mut fftwf_complex,
    out: *mut f32,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: two lengths.
    unsafe { plan("fftwf_plan_dft_c2r_2d", C2R, S, 2, [n0, n1].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_c2r_3d(
    n0: c_int,
    n1: c_int,
    n2: c_int,
    in_: *mut fftw_complex,
    out: *mut f64,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: three lengths.
    unsafe { plan("fftw_plan_dft_c2r_3d", C2R, D, 3, [n0, n1, n2].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_c2r_3d(
    n0: c_int,
    n1: c_int,
    n2: c_int,
    in_: *mut fftwf_complex,
    out: *mut f32,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: three lengths.
    unsafe { plan("fftwf_plan_dft_c2r_3d", C2R, S, 3, [n0, n1, n2].as_ptr(), in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftw_plan_dft_c2r(
    rank: c_int,
    n: *const c_int,
    in_: *mut fftw_complex,
    out: *mut f64,
    flags: c_uint,
) -> fftw_plan {
    // SAFETY: the caller's lengths.
    unsafe { plan("fftw_plan_dft_c2r", C2R, D, rank, n, in_.cast(), out.cast(), flags) }
}

pub unsafe fn fftwf_plan_dft_c2r(
    rank: c_int,
    n: *const c_int,
    in_: *mut fftwf_complex,
    out: *mut f32,
    flags: c_uint,
) -> fftwf_plan {
    // SAFETY: the caller's lengths.
    unsafe { plan("fftwf_plan_dft_c2r", C2R, S, rank, n, in_.cast(), out.cast(), flags) }
}

/// The plan behind a handle.
///
/// # Safety
/// `p` is null or a plan of this library, not being destroyed.
unsafe fn plan_ref<'a, T>(p: *mut T) -> Result<&'a FftwPlan, Error> {
    // SAFETY: the caller's.
    unsafe { p.cast::<FftwPlan>().as_ref() }.ok_or(Error::InvalidArg("plan argument cannot be nullptr."))
}

/// Executes the plan on the buffers it was made with.
///
/// # Safety
/// As `fftw_execute`'s.
unsafe fn execute<T>(function: &str, p: *mut T) {
    // SAFETY: the caller's.
    let r = unsafe { plan_ref(p) }.and_then(|p| p.execute(p.creation_in, p.creation_out));
    if let Err(e) = r {
        report(function, e);
    }
}

/// Executes the plan on new buffers of its placement; `kind_ok` says whether the plan's kind fits the function.
///
/// # Safety
/// As `fftw_execute_dft`'s.
unsafe fn execute_new<T>(
    function: &str,
    p: *mut T,
    input: *mut c_void,
    output: *mut c_void,
    kind_ok: fn(u32) -> bool,
    kind_error: &'static str,
) {
    // SAFETY: the caller's.
    let r = unsafe { plan_ref(p) }.and_then(|p| {
        if !kind_ok(p.kind) {
            return Err(Error::InvalidArg(kind_error));
        }
        let placement = if input == output { rocfft_placement_inplace } else { rocfft_placement_notinplace };
        if placement != p.placement {
            return Err(Error::InvalidArg(
                "I/O data pointers used at execution must use the same placement as defined at plan creation.",
            ));
        }
        p.execute(input, output)
    });
    if let Err(e) = r {
        report(function, e);
    }
}

fn complex_kind(k: u32) -> bool {
    k == rocfft_transform_type_complex_forward || k == rocfft_transform_type_complex_inverse
}

const NOT_COMPLEX: &str = "this function rejects plans created for real DFT(s), i.e., plans created by any of the \
                           fftw_plan_*_r2c or fftw_plan_*_c2r functions.";
const NOT_R2C: &str = "this function requires a plan for real forward DFT(s), i.e., a plan created by any of the \
                       fftw_plan_*_r2c functions.";
const NOT_C2R: &str = "this function requires a plan for real backward DFT(s), i.e., a plan created by any of the \
                       fftw_plan_*_c2r functions.";

pub unsafe fn fftw_execute(plan: fftw_plan) {
    // SAFETY: the caller's plan.
    unsafe { execute("fftw_execute", plan) }
}

pub unsafe fn fftwf_execute(plan: fftwf_plan) {
    // SAFETY: the caller's plan.
    unsafe { execute("fftwf_execute", plan) }
}

pub unsafe fn fftw_execute_dft(plan: fftw_plan, in_: *mut fftw_complex, out: *mut fftw_complex) {
    // SAFETY: the caller's plan and buffers.
    unsafe { execute_new("fftw_execute_dft", plan, in_.cast(), out.cast(), complex_kind, NOT_COMPLEX) }
}

pub unsafe fn fftwf_execute_dft(plan: fftwf_plan, in_: *mut fftwf_complex, out: *mut fftwf_complex) {
    // SAFETY: the caller's plan and buffers.
    unsafe { execute_new("fftwf_execute_dft", plan, in_.cast(), out.cast(), complex_kind, NOT_COMPLEX) }
}

pub unsafe fn fftw_execute_dft_r2c(plan: fftw_plan, in_: *mut f64, out: *mut fftw_complex) {
    // SAFETY: the caller's plan and buffers.
    unsafe { execute_new("fftw_execute_dft_r2c", plan, in_.cast(), out.cast(), |k| k == R2C, NOT_R2C) }
}

pub unsafe fn fftwf_execute_dft_r2c(plan: fftwf_plan, in_: *mut f32, out: *mut fftwf_complex) {
    // SAFETY: the caller's plan and buffers.
    unsafe { execute_new("fftwf_execute_dft_r2c", plan, in_.cast(), out.cast(), |k| k == R2C, NOT_R2C) }
}

pub unsafe fn fftw_execute_dft_c2r(plan: fftw_plan, in_: *mut fftw_complex, out: *mut f64) {
    // SAFETY: the caller's plan and buffers.
    unsafe { execute_new("fftw_execute_dft_c2r", plan, in_.cast(), out.cast(), |k| k == C2R, NOT_C2R) }
}

pub unsafe fn fftwf_execute_dft_c2r(plan: fftwf_plan, in_: *mut fftwf_complex, out: *mut f32) {
    // SAFETY: the caller's plan and buffers.
    unsafe { execute_new("fftwf_execute_dft_c2r", plan, in_.cast(), out.cast(), |k| k == C2R, NOT_C2R) }
}

pub unsafe fn fftw_destroy_plan(plan: fftw_plan) {
    if !plan.is_null() {
        // SAFETY: a plan of this library, destroyed once.
        drop(unsafe { Box::from_raw(plan.cast::<FftwPlan>()) });
    }
}

pub unsafe fn fftwf_destroy_plan(plan: fftwf_plan) {
    // SAFETY: the caller's.
    unsafe { fftw_destroy_plan(plan.cast()) }
}

/// How `fftw_malloc` allocated a block, which `fftw_free` frees it with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HostAlloc {
    Pinned,
    Pageable,
}

/// The blocks of `fftw_malloc` not yet freed, by address.
static HOST_ALLOCS: Mutex<Option<HashMap<usize, HostAlloc>>> = Mutex::new(None);

fn host_allocs() -> std::sync::MutexGuard<'static, Option<HashMap<usize, HostAlloc>>> {
    HOST_ALLOCS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `bytes` of host memory: page-locked within its limit, else pageable within its, else null (also when the size
/// rounded up to the alignment does not fit).
fn alloc_host(function: &str, bytes: usize) -> *mut c_void {
    if bytes == 0 {
        return std::ptr::null_mut();
    }
    let (p, kind) = if bytes <= env_bytes("HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC", usize::MAX) {
        let p = device::alloc_host(bytes).unwrap_or_else(|_| {
            report(function, Error::Alloc("allocation for pinned host memory failed."));
            std::ptr::null_mut()
        });
        (p, HostAlloc::Pinned)
    } else if bytes <= env_bytes("HIPFFTW_BYTE_SIZE_LIMIT_PAGEABLE_HOST_ALLOC", usize::MAX) {
        let Some(size) = bytes.checked_next_multiple_of(64) else { return std::ptr::null_mut() };
        // SAFETY: a size that is a multiple of the alignment, as aligned_alloc wants.
        (unsafe { aligned_alloc(64, size) }, HostAlloc::Pageable)
    } else {
        return std::ptr::null_mut();
    };
    if !p.is_null() {
        host_allocs().get_or_insert_with(HashMap::new).insert(p as usize, kind);
    }
    p
}

pub fn fftw_malloc(n: usize) -> *mut c_void {
    alloc_host("fftw_malloc", n)
}

pub fn fftwf_malloc(n: usize) -> *mut c_void {
    alloc_host("fftwf_malloc", n)
}

pub fn fftw_alloc_real(n: usize) -> *mut f64 {
    alloc_host("fftw_alloc_real", n.saturating_mul(8)).cast()
}

pub fn fftwf_alloc_real(n: usize) -> *mut f32 {
    alloc_host("fftwf_alloc_real", n.saturating_mul(4)).cast()
}

pub fn fftw_alloc_complex(n: usize) -> *mut fftw_complex {
    alloc_host("fftw_alloc_complex", n.saturating_mul(16)).cast()
}

pub fn fftwf_alloc_complex(n: usize) -> *mut fftwf_complex {
    alloc_host("fftwf_alloc_complex", n.saturating_mul(8)).cast()
}

/// Frees memory with the function that allocated it: `fftw_malloc`'s page-locked or pageable blocks; otherwise,
/// as hipFFTW does, device and managed memory with the device's free and unregistered memory with the C
/// allocator's. Page-locked memory `fftw_malloc` did not allocate (registered by the program) is left to the
/// program, as hipFFTW's `hipHostFree` refuses it.
pub unsafe fn fftw_free(p: *mut c_void) {
    if p.is_null() {
        return;
    }
    let ours = host_allocs().as_mut().and_then(|m| m.remove(&(p as usize)));
    match (ours, device::memory(p)) {
        // SAFETY: page-locked memory of `alloc_host`, freed once.
        (Some(HostAlloc::Pinned), _) => unsafe { device::free_host(p) },
        // SAFETY: memory of `aligned_alloc`, freed once.
        (Some(HostAlloc::Pageable), _) => unsafe { free(p) },
        (None, Memory::Device(_) | Memory::Managed) => device::free(p as u64),
        (None, Memory::Host) => {}
        // SAFETY: memory of the C allocator, freed once.
        (None, Memory::Unregistered) => unsafe { free(p) },
    }
}

pub unsafe fn fftwf_free(p: *mut c_void) {
    // SAFETY: the caller's.
    unsafe { fftw_free(p) }
}

pub fn fftw_cleanup() {}

pub fn fftwf_cleanup() {}

pub unsafe fn fftw_print_plan(_plan: fftw_plan) {}

pub unsafe fn fftwf_print_plan(_plan: fftwf_plan) {}

pub fn fftw_set_timelimit(_t: f64) {}

pub fn fftwf_set_timelimit(_t: f64) {}

pub unsafe fn fftw_cost(_plan: fftw_plan) -> f64 {
    0.0
}

pub unsafe fn fftwf_cost(_plan: fftw_plan) -> f64 {
    0.0
}

pub unsafe fn fftw_flops(_plan: fftw_plan, _add: *mut f64, _mul: *mut f64, _fma: *mut f64) {}

pub unsafe fn fftwf_flops(_plan: fftw_plan, _add: *mut f64, _mul: *mut f64, _fma: *mut f64) {}
