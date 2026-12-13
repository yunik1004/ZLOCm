//! librocrand's functions (`rocrand.h`) as rocRAND's `library/src/rocrand.cpp` defines them: a null generator is
//! `ROCRAND_STATUS_NOT_CREATED`, a null result pointer or a non-positive lambda `ROCRAND_STATUS_OUT_OF_RANGE`, and the
//! rest is the generator's ([`Generator`]).

#![allow(non_snake_case, clippy::missing_safety_doc)]

use crate::discrete;
use crate::generator::{Generator, Kind, half_to_f64};
use crate::tables;
use std::ffi::{c_int, c_void};
use zlocm_rand_sys::rocrand_direction_vector_set::*;
use zlocm_rand_sys::rocrand_status::*;
use zlocm_rand_sys::*;

library_entry!(crate::entry::RocRand);

type Status = rocrand_status::Type;

/// The generator behind a handle, `None` for null; its context is current until the entry point returns.
///
/// # Safety
/// `g` is null or a handle `create` made and `rocrand_destroy_generator` has not destroyed, used by one thread at a
/// time.
unsafe fn generator<'a>(g: rocrand_generator) -> Option<&'a mut Generator> {
    // SAFETY: the caller's.
    let g = unsafe { g.cast::<Generator>().as_mut() }?;
    // A failure to switch fails the generator's first GPU call instead.
    let _ = g.bind();
    Some(g)
}

fn create(out: Option<&mut rocrand_generator>, rng: rocrand_rng_type::Type, host: bool, host_func: bool) -> Status {
    // rocRAND writes through the pointer unchecked; a null one is out of range here, as for its other outputs.
    let Some(out) = out else { return ROCRAND_STATUS_OUT_OF_RANGE };
    match Generator::new(rng, host, host_func) {
        Ok(g) => {
            *out = Box::into_raw(g).cast();
            ROCRAND_STATUS_SUCCESS
        }
        Err(s) => s,
    }
}

pub fn rocrand_create_generator(out: Option<&mut rocrand_generator>, rng: rocrand_rng_type::Type) -> Status {
    create(out, rng, false, false)
}

/// A host generator whose launches are host functions in its stream (rocRAND's `host_system<true>`).
pub fn rocrand_create_generator_host(out: Option<&mut rocrand_generator>, rng: rocrand_rng_type::Type) -> Status {
    create(out, rng, true, true)
}

/// A host generator running on the calling thread (rocRAND's `host_system<false>`).
pub fn rocrand_create_generator_host_blocking(
    out: Option<&mut rocrand_generator>,
    rng: rocrand_rng_type::Type,
) -> Status {
    create(out, rng, true, false)
}

/// Destroys a generator; null is a success, as `delete` of null is.
pub unsafe fn rocrand_destroy_generator(g: rocrand_generator) -> Status {
    if !g.is_null() {
        // SAFETY: the caller's: `g` came from `create` and is destroyed once.
        drop(unsafe { Box::from_raw(g.cast::<Generator>()) });
    }
    ROCRAND_STATUS_SUCCESS
}

/// Generates `n` values of `kind` into `data`.
///
/// # Safety
/// As [`generator`]; `data` is null or writable for `n` values of `kind` where the generator writes.
unsafe fn generate(g: rocrand_generator, data: *mut c_void, n: usize, kind: Kind, a: f64, b: f64) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    // SAFETY: the caller's.
    unsafe { g.generate(data, n, kind, a, b) }
}

pub unsafe fn rocrand_generate(g: rocrand_generator, data: *mut u32, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::U32, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_long_long(g: rocrand_generator, data: *mut u64, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::U64, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_char(g: rocrand_generator, data: *mut u8, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::U8, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_short(g: rocrand_generator, data: *mut u16, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::U16, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_uniform(g: rocrand_generator, data: *mut f32, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::F32, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_uniform_double(g: rocrand_generator, data: *mut f64, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::F64, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_uniform_half(g: rocrand_generator, data: *mut half, n: usize) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::F16, 0.0, 0.0) }
}

pub unsafe fn rocrand_generate_normal(g: rocrand_generator, data: *mut f32, n: usize, mean: f32, sd: f32) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::NormalF32, mean.into(), sd.into()) }
}

pub unsafe fn rocrand_generate_normal_double(
    g: rocrand_generator,
    data: *mut f64,
    n: usize,
    mean: f64,
    sd: f64,
) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::NormalF64, mean, sd) }
}

pub unsafe fn rocrand_generate_normal_half(
    g: rocrand_generator,
    data: *mut half,
    n: usize,
    mean: half,
    sd: half,
) -> Status {
    let (mean, sd) = (half_to_f64(mean.__x), half_to_f64(sd.__x));
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::NormalF16, mean, sd) }
}

pub unsafe fn rocrand_generate_log_normal(
    g: rocrand_generator,
    data: *mut f32,
    n: usize,
    mean: f32,
    sd: f32,
) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::LogNormalF32, mean.into(), sd.into()) }
}

pub unsafe fn rocrand_generate_log_normal_double(
    g: rocrand_generator,
    data: *mut f64,
    n: usize,
    mean: f64,
    sd: f64,
) -> Status {
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::LogNormalF64, mean, sd) }
}

pub unsafe fn rocrand_generate_log_normal_half(
    g: rocrand_generator,
    data: *mut half,
    n: usize,
    mean: half,
    sd: half,
) -> Status {
    let (mean, sd) = (half_to_f64(mean.__x), half_to_f64(sd.__x));
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::LogNormalF16, mean, sd) }
}

pub unsafe fn rocrand_generate_poisson(g: rocrand_generator, data: *mut u32, n: usize, lambda: f64) -> Status {
    if g.is_null() {
        return ROCRAND_STATUS_NOT_CREATED;
    }
    // NaN, which rocRAND's `lambda <= 0.0` lets through, is refused too.
    if lambda.is_nan() || lambda <= 0.0 {
        return ROCRAND_STATUS_OUT_OF_RANGE;
    }
    // SAFETY: the caller's.
    unsafe { generate(g, data.cast(), n, Kind::Poisson, lambda, 0.0) }
}

pub unsafe fn rocrand_initialize_generator(g: rocrand_generator) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    g.init()
}

pub unsafe fn rocrand_set_stream(g: rocrand_generator, stream: hipStream_t) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    // SAFETY: the caller's.
    unsafe { g.set_stream(stream.cast()) }
}

pub unsafe fn rocrand_set_seed(g: rocrand_generator, seed: u64) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    g.set_seed(seed);
    ROCRAND_STATUS_SUCCESS
}

/// `seed` is a `uint4`: `x` in its low 32 bits, `w` in its high ones.
pub unsafe fn rocrand_set_seed_uint4(g: rocrand_generator, seed: uint4) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    g.set_seed_uint4([seed as u32, (seed >> 32) as u32, (seed >> 64) as u32, (seed >> 96) as u32])
}

pub unsafe fn rocrand_set_offset(g: rocrand_generator, offset: u64) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    g.set_offset(offset)
}

pub unsafe fn rocrand_set_ordering(g: rocrand_generator, order: rocrand_ordering::Type) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    g.set_order(order)
}

pub unsafe fn rocrand_set_quasi_random_generator_dimensions(g: rocrand_generator, dimensions: u32) -> Status {
    // SAFETY: the caller's.
    let Some(g) = (unsafe { generator(g) }) else { return ROCRAND_STATUS_NOT_CREATED };
    g.set_dimensions(dimensions)
}

pub fn rocrand_get_version(version: Option<&mut c_int>) -> Status {
    let Some(v) = version else { return ROCRAND_STATUS_OUT_OF_RANGE };
    *v = ROCRAND_VERSION as c_int;
    ROCRAND_STATUS_SUCCESS
}

pub fn rocrand_create_poisson_distribution(lambda: f64, out: Option<&mut rocrand_discrete_distribution>) -> Status {
    let Some(out) = out else { return ROCRAND_STATUS_OUT_OF_RANGE };
    if lambda.is_nan() || lambda <= 0.0 {
        return ROCRAND_STATUS_OUT_OF_RANGE;
    }
    let (p, size, offset) = discrete::poisson_probabilities(lambda);
    match discrete::create(p, size, offset) {
        Ok(d) => {
            *out = d;
            ROCRAND_STATUS_SUCCESS
        }
        Err(s) => s,
    }
}

pub unsafe fn rocrand_create_discrete_distribution(
    probabilities: *const f64,
    size: u32,
    offset: u32,
    out: Option<&mut rocrand_discrete_distribution>,
) -> Status {
    let Some(out) = out else { return ROCRAND_STATUS_OUT_OF_RANGE };
    if size == 0 || probabilities.is_null() {
        return ROCRAND_STATUS_OUT_OF_RANGE;
    }
    // SAFETY: the caller's: `probabilities` holds `size` values in host memory.
    let p = unsafe { std::slice::from_raw_parts(probabilities, size as usize) }.to_vec();
    match discrete::create(p, size, offset) {
        Ok(d) => {
            *out = d;
            ROCRAND_STATUS_SUCCESS
        }
        Err(s) => s,
    }
}

pub fn rocrand_destroy_discrete_distribution(d: rocrand_discrete_distribution) -> Status {
    if d.is_null() {
        return ROCRAND_STATUS_OUT_OF_RANGE;
    }
    discrete::destroy(d)
}

/// Writes the table's address.
fn table<T>(out: Option<&mut *const T>, table: &'static [T]) -> Status {
    let Some(out) = out else { return ROCRAND_STATUS_OUT_OF_RANGE };
    *out = table.as_ptr();
    ROCRAND_STATUS_SUCCESS
}

pub fn rocrand_get_direction_vectors32(
    vectors: Option<&mut *const u32>,
    set: rocrand_direction_vector_set::Type,
) -> Status {
    match set {
        ROCRAND_DIRECTION_VECTORS_32_JOEKUO6 => table(vectors, tables::vectors32()),
        ROCRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6 => table(vectors, tables::scrambled_vectors32()),
        _ => ROCRAND_STATUS_OUT_OF_RANGE,
    }
}

pub fn rocrand_get_direction_vectors64(
    vectors: Option<&mut *const u64>,
    set: rocrand_direction_vector_set::Type,
) -> Status {
    match set {
        ROCRAND_DIRECTION_VECTORS_64_JOEKUO6 => table(vectors, tables::vectors64()),
        ROCRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6 => table(vectors, tables::scrambled_vectors64()),
        _ => ROCRAND_STATUS_OUT_OF_RANGE,
    }
}

pub fn rocrand_get_scramble_constants32(constants: Option<&mut *const u32>) -> Status {
    table(constants, tables::constants32())
}

pub fn rocrand_get_scramble_constants64(constants: Option<&mut *const u64>) -> Status {
    table(constants, tables::constants64())
}
