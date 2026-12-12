//! libhiprand's functions (`hiprand.h`) as hipRAND's `library/src/amd_detail/hiprand.cpp` defines them over rocRAND:
//! each converts its type, ordering or direction vector set to rocRAND's (an unknown one is
//! `HIPRAND_STATUS_TYPE_ERROR`), calls the rocRAND function, and converts its status. A host generator is rocRAND's
//! blocking one, as in hipRAND's AMD build.

#![allow(non_snake_case, clippy::missing_safety_doc)]

use crate::rocrand as roc;
use std::ffi::c_int;
use zlocm_rand_sys::hiprandDirectionVectorSet::*;
use zlocm_rand_sys::hiprandOrdering::*;
use zlocm_rand_sys::hiprandRngType::*;
use zlocm_rand_sys::hiprandStatus::*;
use zlocm_rand_sys::rocrand_direction_vector_set::*;
use zlocm_rand_sys::rocrand_ordering::*;
use zlocm_rand_sys::rocrand_rng_type::*;
use zlocm_rand_sys::rocrand_status::*;
use zlocm_rand_sys::*;

library_entry!(crate::entry::HipRand);

/// hipRAND's status for rocRAND's (`to_hiprand_status`).
pub fn status(s: rocrand_status::Type) -> hiprandStatus_t {
    match s {
        ROCRAND_STATUS_SUCCESS => HIPRAND_STATUS_SUCCESS,
        ROCRAND_STATUS_NOT_CREATED => HIPRAND_STATUS_NOT_INITIALIZED,
        ROCRAND_STATUS_VERSION_MISMATCH => HIPRAND_STATUS_VERSION_MISMATCH,
        ROCRAND_STATUS_ALLOCATION_FAILED => HIPRAND_STATUS_ALLOCATION_FAILED,
        ROCRAND_STATUS_TYPE_ERROR => HIPRAND_STATUS_TYPE_ERROR,
        ROCRAND_STATUS_OUT_OF_RANGE => HIPRAND_STATUS_OUT_OF_RANGE,
        ROCRAND_STATUS_LENGTH_NOT_MULTIPLE => HIPRAND_STATUS_LENGTH_NOT_MULTIPLE,
        ROCRAND_STATUS_DOUBLE_PRECISION_REQUIRED => HIPRAND_STATUS_DOUBLE_PRECISION_REQUIRED,
        ROCRAND_STATUS_LAUNCH_FAILURE => HIPRAND_STATUS_LAUNCH_FAILURE,
        _ => HIPRAND_STATUS_INTERNAL_ERROR,
    }
}

/// rocRAND's type for hipRAND's (`to_rocrand_rng_type`); `HIPRAND_RNG_TEST` and unknown values have none.
pub fn rng_type(t: hiprandRngType_t) -> Option<rocrand_rng_type::Type> {
    Some(match t {
        HIPRAND_RNG_PSEUDO_DEFAULT => ROCRAND_RNG_PSEUDO_DEFAULT,
        HIPRAND_RNG_PSEUDO_XORWOW => ROCRAND_RNG_PSEUDO_XORWOW,
        HIPRAND_RNG_PSEUDO_MRG32K3A => ROCRAND_RNG_PSEUDO_MRG32K3A,
        HIPRAND_RNG_PSEUDO_MTGP32 => ROCRAND_RNG_PSEUDO_MTGP32,
        HIPRAND_RNG_PSEUDO_PHILOX4_32_10 => ROCRAND_RNG_PSEUDO_PHILOX4_32_10,
        HIPRAND_RNG_PSEUDO_MT19937 => ROCRAND_RNG_PSEUDO_MT19937,
        HIPRAND_RNG_QUASI_DEFAULT => ROCRAND_RNG_QUASI_DEFAULT,
        HIPRAND_RNG_QUASI_SOBOL32 => ROCRAND_RNG_QUASI_SOBOL32,
        HIPRAND_RNG_QUASI_SCRAMBLED_SOBOL32 => ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL32,
        HIPRAND_RNG_QUASI_SOBOL64 => ROCRAND_RNG_QUASI_SOBOL64,
        HIPRAND_RNG_QUASI_SCRAMBLED_SOBOL64 => ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64,
        _ => return None,
    })
}

fn ordering(o: hiprandOrdering_t) -> Option<rocrand_ordering::Type> {
    Some(match o {
        HIPRAND_ORDERING_PSEUDO_BEST => ROCRAND_ORDERING_PSEUDO_BEST,
        HIPRAND_ORDERING_PSEUDO_DEFAULT => ROCRAND_ORDERING_PSEUDO_DEFAULT,
        HIPRAND_ORDERING_PSEUDO_SEEDED => ROCRAND_ORDERING_PSEUDO_SEEDED,
        HIPRAND_ORDERING_PSEUDO_LEGACY => ROCRAND_ORDERING_PSEUDO_LEGACY,
        HIPRAND_ORDERING_PSEUDO_DYNAMIC => ROCRAND_ORDERING_PSEUDO_DYNAMIC,
        HIPRAND_ORDERING_QUASI_DEFAULT => ROCRAND_ORDERING_QUASI_DEFAULT,
        _ => return None,
    })
}

/// rocRAND's set for hipRAND's. (hipRAND throws outside a `try` for an unknown set, which terminates the program;
/// here it is a type error.)
fn direction_set(s: hiprandDirectionVectorSet_t) -> Option<rocrand_direction_vector_set::Type> {
    Some(match s {
        HIPRAND_DIRECTION_VECTORS_32_JOEKUO6 => ROCRAND_DIRECTION_VECTORS_32_JOEKUO6,
        HIPRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6 => ROCRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6,
        HIPRAND_DIRECTION_VECTORS_64_JOEKUO6 => ROCRAND_DIRECTION_VECTORS_64_JOEKUO6,
        HIPRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6 => ROCRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6,
        _ => return None,
    })
}

pub fn hiprandCreateGenerator(g: Option<&mut hiprandGenerator_t>, t: hiprandRngType_t) -> hiprandStatus_t {
    let Some(t) = rng_type(t) else { return HIPRAND_STATUS_TYPE_ERROR };
    status(roc::rocrand_create_generator(g, t))
}

pub fn hiprandCreateGeneratorHost(g: Option<&mut hiprandGenerator_t>, t: hiprandRngType_t) -> hiprandStatus_t {
    let Some(t) = rng_type(t) else { return HIPRAND_STATUS_TYPE_ERROR };
    status(roc::rocrand_create_generator_host_blocking(g, t))
}

pub unsafe fn hiprandDestroyGenerator(g: hiprandGenerator_t) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_destroy_generator(g) })
}

pub unsafe fn hiprandGenerate(g: hiprandGenerator_t, data: *mut u32, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate(g, data, n) })
}

pub unsafe fn hiprandGenerateChar(g: hiprandGenerator_t, data: *mut u8, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_char(g, data, n) })
}

pub unsafe fn hiprandGenerateShort(g: hiprandGenerator_t, data: *mut u16, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_short(g, data, n) })
}

pub unsafe fn hiprandGenerateLongLong(g: hiprandGenerator_t, data: *mut u64, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_long_long(g, data, n) })
}

pub unsafe fn hiprandGenerateUniform(g: hiprandGenerator_t, data: *mut f32, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_uniform(g, data, n) })
}

pub unsafe fn hiprandGenerateUniformDouble(g: hiprandGenerator_t, data: *mut f64, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_uniform_double(g, data, n) })
}

pub unsafe fn hiprandGenerateUniformHalf(g: hiprandGenerator_t, data: *mut half, n: usize) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_uniform_half(g, data, n) })
}

pub unsafe fn hiprandGenerateNormal(
    g: hiprandGenerator_t,
    data: *mut f32,
    n: usize,
    m: f32,
    s: f32,
) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_normal(g, data, n, m, s) })
}

pub unsafe fn hiprandGenerateNormalDouble(
    g: hiprandGenerator_t,
    data: *mut f64,
    n: usize,
    m: f64,
    s: f64,
) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_normal_double(g, data, n, m, s) })
}

pub unsafe fn hiprandGenerateNormalHalf(
    g: hiprandGenerator_t,
    data: *mut half,
    n: usize,
    m: half,
    s: half,
) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_normal_half(g, data, n, m, s) })
}

pub unsafe fn hiprandGenerateLogNormal(
    g: hiprandGenerator_t,
    data: *mut f32,
    n: usize,
    m: f32,
    s: f32,
) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_log_normal(g, data, n, m, s) })
}

pub unsafe fn hiprandGenerateLogNormalDouble(
    g: hiprandGenerator_t,
    data: *mut f64,
    n: usize,
    m: f64,
    s: f64,
) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_log_normal_double(g, data, n, m, s) })
}

pub unsafe fn hiprandGenerateLogNormalHalf(
    g: hiprandGenerator_t,
    data: *mut half,
    n: usize,
    m: half,
    s: half,
) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_log_normal_half(g, data, n, m, s) })
}

pub unsafe fn hiprandGeneratePoisson(g: hiprandGenerator_t, data: *mut u32, n: usize, lambda: f64) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_generate_poisson(g, data, n, lambda) })
}

pub unsafe fn hiprandGenerateSeeds(g: hiprandGenerator_t) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_initialize_generator(g) })
}

pub unsafe fn hiprandSetStream(g: hiprandGenerator_t, stream: hipStream_t) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_set_stream(g, stream) })
}

pub unsafe fn hiprandSetPseudoRandomGeneratorSeed(g: hiprandGenerator_t, seed: u64) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_set_seed(g, seed) })
}

pub unsafe fn hiprandSetGeneratorOffset(g: hiprandGenerator_t, offset: u64) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_set_offset(g, offset) })
}

pub unsafe fn hiprandSetGeneratorOrdering(g: hiprandGenerator_t, order: hiprandOrdering_t) -> hiprandStatus_t {
    let Some(order) = ordering(order) else { return HIPRAND_STATUS_TYPE_ERROR };
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_set_ordering(g, order) })
}

pub unsafe fn hiprandSetQuasiRandomGeneratorDimensions(g: hiprandGenerator_t, dimensions: u32) -> hiprandStatus_t {
    // SAFETY: the caller's.
    status(unsafe { roc::rocrand_set_quasi_random_generator_dimensions(g, dimensions) })
}

/// rocRAND's version, as hipRAND answers (it calls `rocrand_get_version`).
pub fn hiprandGetVersion(version: Option<&mut c_int>) -> hiprandStatus_t {
    status(roc::rocrand_get_version(version))
}

pub fn hiprandCreatePoissonDistribution(
    lambda: f64,
    out: Option<&mut hiprandDiscreteDistribution_t>,
) -> hiprandStatus_t {
    status(roc::rocrand_create_poisson_distribution(lambda, out))
}

pub fn hiprandDestroyDistribution(d: hiprandDiscreteDistribution_t) -> hiprandStatus_t {
    status(roc::rocrand_destroy_discrete_distribution(d))
}

/// The direction vectors as hipRAND hands them out: rocRAND's table, as an array of 32-vector arrays.
pub fn hiprandGetDirectionVectors32(
    vectors: Option<&mut *mut hiprandDirectionVectors32_t>,
    set: hiprandDirectionVectorSet_t,
) -> hiprandStatus_t {
    let Some(set) = direction_set(set) else { return HIPRAND_STATUS_TYPE_ERROR };
    let Some(vectors) = vectors else { return status(roc::rocrand_get_direction_vectors32(None, set)) };
    let mut p = std::ptr::null();
    let s = roc::rocrand_get_direction_vectors32(Some(&mut p), set);
    if s == ROCRAND_STATUS_SUCCESS {
        *vectors = p.cast_mut().cast();
    }
    status(s)
}

/// As [`hiprandGetDirectionVectors32`], of 64 vectors.
pub fn hiprandGetDirectionVectors64(
    vectors: Option<&mut *mut hiprandDirectionVectors64_t>,
    set: hiprandDirectionVectorSet_t,
) -> hiprandStatus_t {
    let Some(set) = direction_set(set) else { return HIPRAND_STATUS_TYPE_ERROR };
    let Some(vectors) = vectors else { return status(roc::rocrand_get_direction_vectors64(None, set)) };
    let mut p = std::ptr::null();
    let s = roc::rocrand_get_direction_vectors64(Some(&mut p), set);
    if s == ROCRAND_STATUS_SUCCESS {
        *vectors = p.cast_mut().cast();
    }
    status(s)
}

pub fn hiprandGetScrambleConstants32(constants: Option<&mut *const u32>) -> hiprandStatus_t {
    status(roc::rocrand_get_scramble_constants32(constants))
}

pub fn hiprandGetScrambleConstants64(constants: Option<&mut *const u64>) -> hiprandStatus_t {
    status(roc::rocrand_get_scramble_constants64(constants))
}
