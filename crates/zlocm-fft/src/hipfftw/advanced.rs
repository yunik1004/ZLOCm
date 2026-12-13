//! Batched and general layout planners from ROCm's hipFFTW 7.14.1.

use super::{C2R, D, Error, FftwPlan, R2C, S, call, create, layout::Layout, report, sign_kind};
use std::ffi::{c_int, c_uint, c_void};
use zlocm_fft_sys::{fftw_complex, fftw_plan, fftwf_complex, fftwf_plan};

/// FFTW's dimension length and input/output strides. For the batch dimension, the stride fields
/// give the distances to the next transform. The C guru64 interface uses ptrdiff_t fields.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FftwDim<T> {
    pub n: T,
    pub is: T,
    pub os: T,
}

fn rank(rank: c_int) -> Result<usize, Error> {
    match rank {
        1..=3 => Ok(rank as usize),
        ..=0 => Err(Error::InvalidArg("rank values must be strictly positive.")),
        _ => Err(Error::Unsupported("rank values larger than 3 are not supported.")),
    }
}

fn finish<T>(function: &str, plan: Result<FftwPlan, Error>) -> *mut T {
    match plan {
        Ok(plan) => Box::into_raw(Box::new(plan)).cast(),
        Err(error) => {
            report(function, error);
            std::ptr::null_mut()
        }
    }
}

/// Reads the caller's array of `count` entries, treating a null pointer as an omitted array.
unsafe fn optional_array<'a, T>(array: *const T, count: usize) -> Option<&'a [T]> {
    if array.is_null() { None } else { Some(unsafe { crate::rocfft::slice(array, count) }) }
}

unsafe fn many(
    rank_value: c_int,
    n: *const c_int,
    batch: c_int,
    pointers: [*mut c_void; 2],
    embeds: [*const c_int; 2],
    strides: [c_int; 2],
    distances: [c_int; 2],
    kind: u32,
    precision: u32,
    flags: c_uint,
) -> Result<FftwPlan, Error> {
    let rank = rank(rank_value)?;
    let lengths =
        unsafe { optional_array(n, rank) }.ok_or(Error::InvalidArg("lengths argument must not be nullptr."))?;
    let embeds = embeds.map(|embed| unsafe { optional_array(embed, rank) });
    let [input, output] = pointers;
    let layout = Layout::many(kind, input == output, lengths, embeds, strides, batch, distances)?;
    create(kind, precision, layout, input, output, flags)
}

unsafe fn guru<T>(
    rank_value: c_int,
    dims: *const FftwDim<T>,
    howmany_rank: c_int,
    howmany_dims: *const FftwDim<T>,
    pointers: [*mut c_void; 2],
    kind: u32,
    precision: u32,
    flags: c_uint,
) -> Result<FftwPlan, Error>
where
    T: Copy + TryInto<usize>,
{
    if howmany_rank <= 0 {
        return Err(Error::InvalidArg("howmany_rank must be strictly positive."));
    }
    if howmany_rank != 1 {
        return Err(Error::Unsupported("howmany_rank values larger than 1 are not supported."));
    }
    let rank = rank(rank_value)?;
    let dims = unsafe { optional_array(dims, rank) }.ok_or(Error::InvalidArg("dims argument must not be nullptr."))?;
    let batch =
        unsafe { howmany_dims.as_ref() }.ok_or(Error::InvalidArg("howmany_dims argument must not be nullptr."))?;
    let layout = Layout::guru(dims, *batch)?;
    let [input, output] = pointers;
    create(kind, precision, layout, input, output, flags)
}

macro_rules! many_planner {
    ($name:ident, $precision:expr, $input:ty, $output:ty, $plan:ty, $kind:expr $(, $sign:ident)?) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            rank: c_int,
            n: *const c_int,
            howmany: c_int,
            input: *mut $input,
            inembed: *const c_int,
            istride: c_int,
            idist: c_int,
            output: *mut $output,
            onembed: *const c_int,
            ostride: c_int,
            odist: c_int,
            $($sign: c_int,)?
            flags: c_uint,
        ) -> $plan {
            let name = stringify!($name);
            call(name, || {
                let plan = $kind.and_then(|kind| unsafe {
                    many(
                        rank, n, howmany, [input.cast(), output.cast()], [inembed, onembed],
                        [istride, ostride], [idist, odist], kind, $precision, flags,
                    )
                });
                finish(name, plan)
            })
        }
    };
}

macro_rules! guru_planner {
    ($name:ident, $precision:expr, $input:ty, $output:ty, $plan:ty, $word:ty, $kind:expr $(, $sign:ident)?) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            rank: c_int,
            dims: *const FftwDim<$word>,
            howmany_rank: c_int,
            howmany_dims: *const FftwDim<$word>,
            input: *mut $input,
            output: *mut $output,
            $($sign: c_int,)?
            flags: c_uint,
        ) -> $plan {
            let name = stringify!($name);
            call(name, || {
                let plan = $kind.and_then(|kind| unsafe {
                    guru(rank, dims, howmany_rank, howmany_dims, [input.cast(), output.cast()], kind, $precision, flags)
                });
                finish(name, plan)
            })
        }
    };
}

many_planner!(fftw_plan_many_dft, D, fftw_complex, fftw_complex, fftw_plan, sign_kind(sign), sign);
many_planner!(fftw_plan_many_dft_r2c, D, f64, fftw_complex, fftw_plan, Ok(R2C));
many_planner!(fftw_plan_many_dft_c2r, D, fftw_complex, f64, fftw_plan, Ok(C2R));
many_planner!(fftwf_plan_many_dft, S, fftwf_complex, fftwf_complex, fftwf_plan, sign_kind(sign), sign);
many_planner!(fftwf_plan_many_dft_r2c, S, f32, fftwf_complex, fftwf_plan, Ok(R2C));
many_planner!(fftwf_plan_many_dft_c2r, S, fftwf_complex, f32, fftwf_plan, Ok(C2R));

guru_planner!(fftw_plan_guru_dft, D, fftw_complex, fftw_complex, fftw_plan, c_int, sign_kind(sign), sign);
guru_planner!(fftw_plan_guru_dft_r2c, D, f64, fftw_complex, fftw_plan, c_int, Ok(R2C));
guru_planner!(fftw_plan_guru_dft_c2r, D, fftw_complex, f64, fftw_plan, c_int, Ok(C2R));
guru_planner!(fftwf_plan_guru_dft, S, fftwf_complex, fftwf_complex, fftwf_plan, c_int, sign_kind(sign), sign);
guru_planner!(fftwf_plan_guru_dft_r2c, S, f32, fftwf_complex, fftwf_plan, c_int, Ok(R2C));
guru_planner!(fftwf_plan_guru_dft_c2r, S, fftwf_complex, f32, fftwf_plan, c_int, Ok(C2R));

guru_planner!(fftw_plan_guru64_dft, D, fftw_complex, fftw_complex, fftw_plan, isize, sign_kind(sign), sign);
guru_planner!(fftw_plan_guru64_dft_r2c, D, f64, fftw_complex, fftw_plan, isize, Ok(R2C));
guru_planner!(fftw_plan_guru64_dft_c2r, D, fftw_complex, f64, fftw_plan, isize, Ok(C2R));
guru_planner!(fftwf_plan_guru64_dft, S, fftwf_complex, fftwf_complex, fftwf_plan, isize, sign_kind(sign), sign);
guru_planner!(fftwf_plan_guru64_dft_r2c, S, f32, fftwf_complex, fftwf_plan, isize, Ok(R2C));
guru_planner!(fftwf_plan_guru64_dft_c2r, S, fftwf_complex, f32, fftwf_plan, isize, Ok(C2R));
