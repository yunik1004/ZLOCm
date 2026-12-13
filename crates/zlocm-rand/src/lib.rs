//! Drop-in `librocrand.so.1` and `libhiprand.so.1` on NVIDIA GPUs, from one crate that
//! zlocm-so links into each, exporting its own list.
//!
//! A generator handle is a boxed [`generator::Generator`] in both APIs, as a hipRAND generator is a rocRAND one on
//! AMD: programs may mix the two. Every generator type runs on rocRAND's own engines and kernels, compiled for
//! NVIDIA (`cu/`), with rocRAND's tables (`tables`, exported as librocrand exports them).

#[macro_use]
mod entry;
pub mod discrete;
pub mod generator;
mod gpu;
pub mod hiprand;
mod host;
pub mod rocrand;
pub mod tables;

use zlocm_rand_sys::*;

zlocm_hip_macros::library_entry_points!(
    rocrand,
    "../zlocm-rand-sys/src/rand.rs",
    "exports-rocrand.txt",
    [
        rocrand_create_discrete_distribution,
        rocrand_create_generator,
        rocrand_create_generator_host,
        rocrand_create_generator_host_blocking,
        rocrand_create_poisson_distribution,
        rocrand_destroy_discrete_distribution,
        rocrand_destroy_generator,
        rocrand_generate,
        rocrand_generate_char,
        rocrand_generate_log_normal,
        rocrand_generate_log_normal_double,
        rocrand_generate_log_normal_half,
        rocrand_generate_long_long,
        rocrand_generate_normal,
        rocrand_generate_normal_double,
        rocrand_generate_normal_half,
        rocrand_generate_poisson,
        rocrand_generate_short,
        rocrand_generate_uniform,
        rocrand_generate_uniform_double,
        rocrand_generate_uniform_half,
        rocrand_get_direction_vectors32,
        rocrand_get_direction_vectors64,
        rocrand_get_scramble_constants32,
        rocrand_get_scramble_constants64,
        rocrand_get_version,
        rocrand_initialize_generator,
        rocrand_set_offset,
        rocrand_set_ordering,
        rocrand_set_quasi_random_generator_dimensions,
        rocrand_set_seed,
        rocrand_set_seed_uint4,
        rocrand_set_stream,
    ],
    // `tables`'.
    [
        rocrand_h_mt19937_jump,
        rocrand_h_scrambled_sobol32_direction_vectors,
        rocrand_h_scrambled_sobol64_direction_vectors,
        rocrand_h_sobol32_direction_vectors,
        rocrand_h_sobol64_direction_vectors,
    ]
);

zlocm_hip_macros::library_entry_points!(
    hiprand,
    "../zlocm-rand-sys/src/rand.rs",
    "exports-hiprand.txt",
    [
        hiprandCreateGenerator,
        hiprandCreateGeneratorHost,
        hiprandCreatePoissonDistribution,
        hiprandDestroyDistribution,
        hiprandDestroyGenerator,
        hiprandGenerate,
        hiprandGenerateChar,
        hiprandGenerateLogNormal,
        hiprandGenerateLogNormalDouble,
        hiprandGenerateLogNormalHalf,
        hiprandGenerateLongLong,
        hiprandGenerateNormal,
        hiprandGenerateNormalDouble,
        hiprandGenerateNormalHalf,
        hiprandGeneratePoisson,
        hiprandGenerateSeeds,
        hiprandGenerateShort,
        hiprandGenerateUniform,
        hiprandGenerateUniformDouble,
        hiprandGenerateUniformHalf,
        hiprandGetDirectionVectors32,
        hiprandGetDirectionVectors64,
        hiprandGetScrambleConstants32,
        hiprandGetScrambleConstants64,
        hiprandGetVersion,
        hiprandSetGeneratorOffset,
        hiprandSetGeneratorOrdering,
        hiprandSetPseudoRandomGeneratorSeed,
        hiprandSetQuasiRandomGeneratorDimensions,
        hiprandSetStream,
    ],
    // `hiprand/typeinfo.cpp`'s.
    [_ZTI13hiprandStatus, _ZTS13hiprandStatus]
);
