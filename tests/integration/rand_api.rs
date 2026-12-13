//! zlocm-rand's rocRAND and hipRAND functions: the statuses rocRAND gives for each wrong argument or unsupported
//! combination, hipRAND's conversions over them, discrete distributions in device memory, generator state across
//! calls (seeds, offsets, orderings, streams) against a CPU Threefry, and the distribution of every output of every
//! generator type. The tests that need no device run without one; the others fail without one.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "rand_common.rs"]
mod rand_common;

use rand_common::*;
use std::ptr::{null, null_mut};
use zlocm_rand::*;
use zlocm_rand_sys::hiprandDirectionVectorSet::*;
use zlocm_rand_sys::hiprandOrdering::*;
use zlocm_rand_sys::hiprandRngType::*;
use zlocm_rand_sys::hiprandStatus::*;
use zlocm_rand_sys::rocrand_direction_vector_set::*;
use zlocm_rand_sys::rocrand_ordering::*;
use zlocm_rand_sys::rocrand_rng_type::*;
use zlocm_rand_sys::rocrand_status::*;
use zlocm_rand_sys::{hiprandGenerator_t, rocrand_discrete_distribution_st};

const ALL: [u32; 15] = [
    ROCRAND_RNG_PSEUDO_XORWOW,
    ROCRAND_RNG_PSEUDO_MRG32K3A,
    ROCRAND_RNG_PSEUDO_MTGP32,
    ROCRAND_RNG_PSEUDO_PHILOX4_32_10,
    ROCRAND_RNG_PSEUDO_MRG31K3P,
    ROCRAND_RNG_PSEUDO_LFSR113,
    ROCRAND_RNG_PSEUDO_MT19937,
    ROCRAND_RNG_PSEUDO_THREEFRY2_32_20,
    ROCRAND_RNG_PSEUDO_THREEFRY2_64_20,
    ROCRAND_RNG_PSEUDO_THREEFRY4_32_20,
    ROCRAND_RNG_PSEUDO_THREEFRY4_64_20,
    ROCRAND_RNG_QUASI_SOBOL32,
    ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL32,
    ROCRAND_RNG_QUASI_SOBOL64,
    ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64,
];

fn is_quasi(rng: u32) -> bool {
    rng >= ROCRAND_RNG_QUASI_DEFAULT
}

fn is_wide(rng: u32) -> bool {
    matches!(
        rng,
        ROCRAND_RNG_PSEUDO_THREEFRY2_64_20
            | ROCRAND_RNG_PSEUDO_THREEFRY4_64_20
            | ROCRAND_RNG_QUASI_SOBOL64
            | ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64
    )
}

#[test]
fn null_arguments_have_rocrands_statuses() {
    let g = null_mut();
    unsafe {
        for out in [Out::U32, Out::U8, Out::U16, Out::U64, Out::F32, Out::F64, Out::F16, Out::Poisson(1.0)] {
            assert_eq!(call(g, null_mut(), 1, out), ROCRAND_STATUS_NOT_CREATED, "{out:?}");
        }
        for out in [Out::NormalF32(0.0, 1.0), Out::NormalF64(0.0, 1.0), Out::NormalF16(0, 0x3c00)] {
            assert_eq!(call(g, null_mut(), 1, out), ROCRAND_STATUS_NOT_CREATED, "{out:?}");
        }
        for out in [Out::LogNormalF32(0.0, 1.0), Out::LogNormalF64(0.0, 1.0), Out::LogNormalF16(0, 0x3c00)] {
            assert_eq!(call(g, null_mut(), 1, out), ROCRAND_STATUS_NOT_CREATED, "{out:?}");
        }
        assert_eq!(rocrand_initialize_generator(g), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_set_stream(g, null_mut()), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_set_seed(g, 1), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_set_seed_uint4(g, 1), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_set_offset(g, 1), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_set_ordering(g, ROCRAND_ORDERING_PSEUDO_DEFAULT), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 1), ROCRAND_STATUS_NOT_CREATED);
        assert_eq!(rocrand_destroy_generator(g), ROCRAND_STATUS_SUCCESS, "deleting null does nothing");
        assert_eq!(rocrand_create_generator(null_mut(), ROCRAND_RNG_PSEUDO_DEFAULT), ROCRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(rocrand_get_version(null_mut()), ROCRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(rocrand_create_poisson_distribution(1.0, null_mut()), ROCRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(rocrand_create_discrete_distribution(null(), 1, 0, null_mut()), ROCRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(rocrand_destroy_discrete_distribution(null_mut()), ROCRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(rocrand_get_scramble_constants32(null_mut()), ROCRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(
            rocrand_get_direction_vectors32(null_mut(), ROCRAND_DIRECTION_VECTORS_64_JOEKUO6),
            ROCRAND_STATUS_OUT_OF_RANGE
        );
        let mut v = null();
        assert_eq!(rocrand_get_direction_vectors64(&mut v, 7), ROCRAND_STATUS_OUT_OF_RANGE);
        let mut version = 0;
        assert_eq!(rocrand_get_version(&mut version), ROCRAND_STATUS_SUCCESS);
        assert_eq!(version, 400200);
    }
}

#[test]
fn hiprand_converts_types_and_statuses() {
    let mut version = 0;
    unsafe {
        assert_eq!(hiprandGetVersion(&mut version), HIPRAND_STATUS_SUCCESS);
        assert_eq!(version, 400200, "hipRAND answers rocRAND's version");
        let mut g: hiprandGenerator_t = null_mut();
        assert_eq!(hiprandCreateGenerator(&mut g, HIPRAND_RNG_TEST), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(hiprandCreateGenerator(&mut g, 406), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(hiprandCreateGeneratorHost(&mut g, 505), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(hiprandGenerate(null_mut(), null_mut(), 1), HIPRAND_STATUS_NOT_INITIALIZED);
        assert_eq!(hiprandGenerateSeeds(null_mut()), HIPRAND_STATUS_NOT_INITIALIZED);
        assert_eq!(hiprandSetGeneratorOrdering(null_mut(), 7), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(
            hiprandSetGeneratorOrdering(null_mut(), HIPRAND_ORDERING_PSEUDO_BEST),
            HIPRAND_STATUS_NOT_INITIALIZED
        );
        assert_eq!(hiprandGetVersion(null_mut()), HIPRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(hiprandDestroyDistribution(null_mut()), HIPRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(hiprandCreatePoissonDistribution(-1.0, &mut null_mut()), HIPRAND_STATUS_OUT_OF_RANGE);
        let mut v32 = null_mut();
        assert_eq!(hiprandGetDirectionVectors32(&mut v32, 99), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(
            hiprandGetDirectionVectors32(&mut v32, HIPRAND_DIRECTION_VECTORS_64_JOEKUO6),
            HIPRAND_STATUS_OUT_OF_RANGE
        );
        let (mut c32, mut c64) = (null(), null());
        assert_eq!(hiprandGetScrambleConstants32(&mut c32), HIPRAND_STATUS_SUCCESS);
        assert_eq!(hiprandGetScrambleConstants64(&mut c64), HIPRAND_STATUS_SUCCESS);
        assert_eq!((*c32, *c64), (0xd091bb5c, 0xd091bb5c22ae9ef6));
    }
}

#[test]
fn hiprand_generators_are_rocrands() {
    if !context() {
        return;
    }
    unsafe {
        // hipRAND's MT19937 and Philox are rocRAND's of other numbers.
        let mut g: hiprandGenerator_t = null_mut();
        assert_eq!(hiprandCreateGenerator(&mut g, HIPRAND_RNG_PSEUDO_MT19937), HIPRAND_STATUS_SUCCESS);
        assert_eq!(hiprandSetGeneratorOffset(g, 1), HIPRAND_STATUS_TYPE_ERROR, "MT19937 has no offset");
        assert_eq!(hiprandSetQuasiRandomGeneratorDimensions(g, 2), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(hiprandGenerateLongLong(g, null_mut(), 2), HIPRAND_STATUS_TYPE_ERROR);
        assert_eq!(hiprandSetGeneratorOrdering(g, HIPRAND_ORDERING_PSEUDO_DYNAMIC), HIPRAND_STATUS_OUT_OF_RANGE);
        assert_eq!(hiprandDestroyGenerator(g), HIPRAND_STATUS_SUCCESS);

        let mut h: hiprandGenerator_t = null_mut();
        assert_eq!(hiprandCreateGenerator(&mut h, HIPRAND_RNG_PSEUDO_PHILOX4_32_10), HIPRAND_STATUS_SUCCESS);
        let r = create(ROCRAND_RNG_PSEUDO_PHILOX4_32_10, false);
        assert_eq!(hiprandSetPseudoRandomGeneratorSeed(h, 77), HIPRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_set_seed(r, 77), ROCRAND_STATUS_SUCCESS);
        assert_eq!(hiprandSetGeneratorOffset(h, 9), HIPRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_set_offset(r, 9), ROCRAND_STATUS_SUCCESS);
        assert_eq!(hiprandGenerateSeeds(h), HIPRAND_STATUS_SUCCESS);
        let mut stream = null_mut();
        let d = zlocm_cuda::driver().unwrap();
        assert_eq!((d.cuStreamCreate)(&mut stream, 0), 0);
        assert_eq!(hiprandSetStream(h, stream.cast()), HIPRAND_STATUS_SUCCESS);
        // Every hipRAND generation function, into one device buffer, against rocRAND's.
        let n = 64;
        let p = upload(&vec![0u8; n * 8]);
        let q = p as *mut u8;
        let hip: [(Out, &dyn Fn() -> u32); 13] = [
            (Out::U32, &|| hiprandGenerate(h, q.cast(), n)),
            (Out::U8, &|| hiprandGenerateChar(h, q, n)),
            (Out::U16, &|| hiprandGenerateShort(h, q.cast(), n)),
            (Out::F32, &|| hiprandGenerateUniform(h, q.cast(), n)),
            (Out::F64, &|| hiprandGenerateUniformDouble(h, q.cast(), n)),
            (Out::F16, &|| hiprandGenerateUniformHalf(h, q.cast(), n)),
            (Out::NormalF32(1.0, 2.0), &|| hiprandGenerateNormal(h, q.cast(), n, 1.0, 2.0)),
            (Out::NormalF64(1.0, 2.0), &|| hiprandGenerateNormalDouble(h, q.cast(), n, 1.0, 2.0)),
            (Out::NormalF16(0x3c00, 0x4000), &|| {
                hiprandGenerateNormalHalf(h, q.cast(), n, to_half(0x3c00), to_half(0x4000))
            }),
            (Out::LogNormalF32(1.0, 2.0), &|| hiprandGenerateLogNormal(h, q.cast(), n, 1.0, 2.0)),
            (Out::LogNormalF64(1.0, 2.0), &|| hiprandGenerateLogNormalDouble(h, q.cast(), n, 1.0, 2.0)),
            (Out::LogNormalF16(0x3c00, 0x4000), &|| {
                hiprandGenerateLogNormalHalf(h, q.cast(), n, to_half(0x3c00), to_half(0x4000))
            }),
            (Out::Poisson(4.0), &|| hiprandGeneratePoisson(h, q.cast(), n, 4.0)),
        ];
        for (out, f) in hip {
            assert_eq!(f(), HIPRAND_STATUS_SUCCESS, "{out:?}");
            assert_eq!((d.cuStreamSynchronize)(stream), 0);
            let mut got = vec![0u8; n * out.size()];
            assert_eq!((d.cuMemcpy)(got.as_mut_ptr() as u64, p, got.len()), 0);
            let want = generate(r, false, out, n, 0).1;
            let want: Vec<u8> = want.iter().flat_map(|v| v.to_le_bytes()[..out.size()].to_vec()).collect();
            assert_eq!(got, want, "{out:?}");
        }
        free(p);
        destroy(r);
        assert_eq!(hiprandDestroyGenerator(h), HIPRAND_STATUS_SUCCESS);
        assert_eq!((d.cuStreamDestroy_v2)(stream), 0);

        // A host generator writes host memory; Sobol's 64-bit words through hipRAND.
        let mut g: hiprandGenerator_t = null_mut();
        assert_eq!(hiprandCreateGeneratorHost(&mut g, HIPRAND_RNG_QUASI_SOBOL64), HIPRAND_STATUS_SUCCESS);
        assert_eq!(hiprandSetQuasiRandomGeneratorDimensions(g, 2), HIPRAND_STATUS_SUCCESS);
        assert_eq!(hiprandSetGeneratorOrdering(g, HIPRAND_ORDERING_QUASI_DEFAULT), HIPRAND_STATUS_SUCCESS);
        let mut v = vec![0u64; 8];
        assert_eq!(hiprandGenerateLongLong(g, v.as_mut_ptr(), 7), HIPRAND_STATUS_LENGTH_NOT_MULTIPLE);
        assert_eq!(hiprandGenerateLongLong(g, v.as_mut_ptr(), 8), HIPRAND_STATUS_SUCCESS);
        // Dimension-major: the first point of each dimension is 0, the second is 1/2.
        assert_eq!(v, [0, 1 << 63, 3 << 62, 1 << 62, 0, 1 << 63, 1 << 62, 3 << 62]);
        assert_eq!(hiprandDestroyGenerator(g), HIPRAND_STATUS_SUCCESS);

        let mut dv = null_mut();
        assert_eq!(hiprandGetDirectionVectors64(&mut dv, HIPRAND_DIRECTION_VECTORS_64_JOEKUO6), HIPRAND_STATUS_SUCCESS);
        assert_eq!((*dv)[0], 1 << 63);
        assert_eq!((*dv.add(1))[0], 1 << 63, "the second dimension's vectors follow the first's 64");
        let mut dv = null_mut();
        assert_eq!(
            hiprandGetDirectionVectors32(&mut dv, HIPRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6),
            HIPRAND_STATUS_SUCCESS
        );
        assert_eq!((*dv)[0], 0x8009c400);

        let mut dis = null_mut();
        assert_eq!(hiprandCreatePoissonDistribution(2.0, &mut dis), HIPRAND_STATUS_SUCCESS);
        assert_eq!(hiprandDestroyDistribution(dis), HIPRAND_STATUS_SUCCESS);
    }
}

#[test]
fn generator_settings_have_rocrands_statuses() {
    if !context() {
        return;
    }
    let pseudo_orders = [
        ROCRAND_ORDERING_PSEUDO_DEFAULT,
        ROCRAND_ORDERING_PSEUDO_DYNAMIC,
        ROCRAND_ORDERING_PSEUDO_BEST,
        ROCRAND_ORDERING_PSEUDO_LEGACY,
        ROCRAND_ORDERING_PSEUDO_SEEDED,
        ROCRAND_ORDERING_QUASI_DEFAULT,
    ];
    let mut g = null_mut();
    unsafe {
        assert_eq!(rocrand_create_generator(&mut g, 999), ROCRAND_STATUS_TYPE_ERROR);
        assert_eq!(rocrand_create_generator_host(&mut g, 0), ROCRAND_STATUS_TYPE_ERROR);
    }
    for rng in ALL {
        for host in [false, true] {
            let g = create(rng, host);
            unsafe {
                let order_ok = |o| match rng {
                    _ if is_quasi(rng) => o == ROCRAND_ORDERING_QUASI_DEFAULT,
                    _ if o == ROCRAND_ORDERING_QUASI_DEFAULT => false,
                    _ if host && o == ROCRAND_ORDERING_PSEUDO_DYNAMIC => false,
                    ROCRAND_RNG_PSEUDO_XORWOW => true,
                    ROCRAND_RNG_PSEUDO_MT19937 => {
                        !matches!(o, ROCRAND_ORDERING_PSEUDO_DYNAMIC | ROCRAND_ORDERING_PSEUDO_SEEDED)
                    }
                    _ => o != ROCRAND_ORDERING_PSEUDO_SEEDED,
                };
                for o in pseudo_orders {
                    let want = if order_ok(o) { ROCRAND_STATUS_SUCCESS } else { ROCRAND_STATUS_OUT_OF_RANGE };
                    assert_eq!(rocrand_set_ordering(g, o), want, "{rng} host {host} order {o}");
                }
                assert_eq!(rocrand_set_ordering(g, 0), ROCRAND_STATUS_OUT_OF_RANGE);
                let offset = if matches!(rng, ROCRAND_RNG_PSEUDO_MTGP32 | ROCRAND_RNG_PSEUDO_MT19937) {
                    ROCRAND_STATUS_TYPE_ERROR
                } else {
                    ROCRAND_STATUS_SUCCESS
                };
                assert_eq!(rocrand_set_offset(g, 4), offset, "{rng} offset");
                assert_eq!(rocrand_set_seed(g, 5), ROCRAND_STATUS_SUCCESS);
                let uint4 =
                    if rng == ROCRAND_RNG_PSEUDO_LFSR113 { ROCRAND_STATUS_SUCCESS } else { ROCRAND_STATUS_TYPE_ERROR };
                assert_eq!(rocrand_set_seed_uint4(g, 5), uint4, "{rng} uint4");
                if is_quasi(rng) {
                    assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 0), ROCRAND_STATUS_OUT_OF_RANGE);
                    assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 20001), ROCRAND_STATUS_OUT_OF_RANGE);
                    assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 20000), ROCRAND_STATUS_SUCCESS);
                    assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 2), ROCRAND_STATUS_SUCCESS);
                    assert_eq!(generate(g, host, Out::F32, 3, 0).0, ROCRAND_STATUS_LENGTH_NOT_MULTIPLE);
                } else {
                    assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 2), ROCRAND_STATUS_TYPE_ERROR);
                }
                let long = if is_wide(rng) { ROCRAND_STATUS_SUCCESS } else { ROCRAND_STATUS_TYPE_ERROR };
                assert_eq!(rocrand_generate_long_long(g, null_mut(), 2), long, "{rng} long long");
                assert_eq!(rocrand_generate_poisson(g, null_mut(), 2, 0.0), ROCRAND_STATUS_OUT_OF_RANGE);
                assert_eq!(rocrand_generate_poisson(g, null_mut(), 2, f64::NAN), ROCRAND_STATUS_OUT_OF_RANGE);
                // Null output and zero counts are successes that generate nothing.
                assert_eq!(rocrand_generate(g, null_mut(), 2), ROCRAND_STATUS_SUCCESS);
                assert_eq!(generate(g, host, Out::U16, 0, 0).0, ROCRAND_STATUS_SUCCESS);
                assert_eq!(rocrand_initialize_generator(g), ROCRAND_STATUS_SUCCESS);
            }
            destroy(g);
        }
    }
}

/// Threefry2x32-20 (Random123's, as rocRAND's engine): the two words of `counter` under `key`.
fn threefry2x32(counter: u64, key: u64) -> [u32; 2] {
    let k = [key as u32, (key >> 32) as u32];
    let ks = [k[0], k[1], 0x1bd11bda ^ k[0] ^ k[1]];
    let rotations = [13, 15, 26, 6, 17, 29, 16, 24];
    let mut x = [(counter as u32).wrapping_add(ks[0]), ((counter >> 32) as u32).wrapping_add(ks[1])];
    for round in 0..20 {
        x[0] = x[0].wrapping_add(x[1]);
        x[1] = x[1].rotate_left(rotations[round % 8]) ^ x[0];
        if round % 4 == 3 {
            let s = round / 4 + 1;
            x[0] = x[0].wrapping_add(ks[s % 3]);
            x[1] = x[1].wrapping_add(ks[(s + 1) % 3]).wrapping_add(s as u32);
        }
    }
    x
}

/// Word `i` of Threefry2x32-20's stream under `seed`.
fn threefry_word(seed: u64, i: u64) -> u64 {
    u64::from(threefry2x32(i / 2, seed)[(i % 2) as usize])
}

#[test]
fn threefry_continues_where_it_stopped() {
    if !context() {
        return;
    }
    for host in [false, true] {
        let g = create(ROCRAND_RNG_PSEUDO_THREEFRY2_32_20, host);
        unsafe { assert_eq!(rocrand_set_seed(g, 0xfeed_beef_1234), ROCRAND_STATUS_SUCCESS) };
        let mut position = 0;
        // Each call continues the stream where the last stopped, odd counts included (a word is one output).
        for n in [1000, 333, 77, 1] {
            let got = generate(g, host, Out::U32, n, 0).1;
            assert!(
                (0..n).all(|i| got[i] == threefry_word(0xfeed_beef_1234, position + i as u64)),
                "host {host} at {position}"
            );
            position += n as u64;
        }
        // A double takes two words, a byte a quarter of one (rounded up to whole words).
        let got = generate(g, host, Out::F64, 5, 0).1;
        let start = position;
        let word = |i: u64| threefry_word(0xfeed_beef_1234, start + i);
        let inv = 1.1102230246251565e-16; // 2^-53
        assert_eq!(f64::from_bits(got[0]), inv + (word(0) | (word(1) >> 11) << 32) as f64 * inv);
        let got = generate(g, host, Out::U8, 5, 0).1;
        assert_eq!(
            got,
            [word(10) & 0xff, (word(10) >> 8) & 0xff, (word(10) >> 16) & 0xff, word(10) >> 24, word(11) & 0xff]
        );
        // The offset counts words, from the start, whatever was generated.
        unsafe { assert_eq!(rocrand_set_offset(g, 12345), ROCRAND_STATUS_SUCCESS) };
        let got = generate(g, host, Out::U32, 100, 0).1;
        assert!((0..100).all(|i| got[i] == threefry_word(0xfeed_beef_1234, 12345 + i as u64)));
        // A new seed starts again at the offset.
        unsafe { assert_eq!(rocrand_set_seed(g, 3), ROCRAND_STATUS_SUCCESS) };
        let got = generate(g, host, Out::U32, 10, 0).1;
        assert!((0..10).all(|i| got[i] == threefry_word(3, 12345 + i as u64)));
        destroy(g);
    }
}

/// Every type but MTGP32, whose engines (one a block) each continue with their own next numbers, so that in rocRAND
/// the values of a second call are not those a single call gives after the first's.
/// Every ordering a type accepts gives its default ordering's values: rocRAND's orderings only choose a launch
/// configuration, the tuned one of `ROCRAND_ORDERING_PSEUDO_DYNAMIC` being the default one on gfx950 (see
/// zlocm-rand's generator module), and `ROCRAND_ORDERING_PSEUDO_SEEDED` has no effect of its own.
#[test]
fn every_ordering_gives_the_default_orderings_values() {
    if !context() {
        return;
    }
    let orders = [
        ROCRAND_ORDERING_PSEUDO_DYNAMIC,
        ROCRAND_ORDERING_PSEUDO_BEST,
        ROCRAND_ORDERING_PSEUDO_LEGACY,
        ROCRAND_ORDERING_PSEUDO_SEEDED,
        ROCRAND_ORDERING_QUASI_DEFAULT,
    ];
    for rng in ALL {
        let default = create(rng, false);
        let want = generate(default, false, Out::U32, 4096, 0).1;
        destroy(default);
        for o in orders {
            let g = create(rng, false);
            if unsafe { rocrand_set_ordering(g, o) } == ROCRAND_STATUS_SUCCESS {
                assert_eq!(generate(g, false, Out::U32, 4096, 0).1, want, "{rng} order {o}");
            }
            destroy(g);
        }
    }
}

#[test]
fn generation_in_parts_is_generation_at_once() {
    if !context() {
        return;
    }
    for rng in ALL.into_iter().filter(|&r| r != ROCRAND_RNG_PSEUDO_MTGP32) {
        let (whole, parts) = (create(rng, false), create(rng, false));
        let all = generate(whole, false, Out::U32, 4096, 0).1;
        let mut joined = generate(parts, false, Out::U32, 1024, 0).1;
        joined.extend(generate(parts, false, Out::U32, 3072, 0).1);
        assert_eq!(all, joined, "{rng}");
        destroy(whole);
        destroy(parts);
    }
}

/// Checks the mean and variance of `n` values of `out` against the distribution's, within `k` standard errors.
fn check_moments(rng: u32, g: zlocm_rand_sys::rocrand_generator, out: Out, mean: f64, var: f64) {
    let n = 1 << 16;
    let (status, bits) = generate(g, false, out, n, 0);
    assert_eq!(status, ROCRAND_STATUS_SUCCESS, "{rng} {out:?}");
    let v = values(out, &bits);
    let (m, s2) = moments(&v);
    // Quasi-random points are far more even than random ones; 6 standard errors bound both.
    let se = (var / n as f64).sqrt();
    assert!((m - mean).abs() < 6.0 * se + 1e-3 * mean.abs(), "{rng} {out:?}: mean {m} want {mean}");
    assert!((s2 - var).abs() < 0.05 * var + 1e-4, "{rng} {out:?}: variance {s2} want {var}");
}

#[test]
fn every_output_of_every_type_has_its_distribution() {
    if !context() {
        return;
    }
    let ln_mean = |m: f64, s: f64| (m + s * s / 2.0).exp();
    let ln_var = |m: f64, s: f64| ((s * s).exp() - 1.0) * (2.0 * m + s * s).exp();
    for rng in ALL {
        let g = create(rng, false);
        unsafe { assert_eq!(rocrand_set_seed(g, 2024), ROCRAND_STATUS_SUCCESS) };
        let uniform = |max: f64| (max / 2.0, (max + 1.0).powi(2) / 12.0);
        let (m, v) = uniform(255.0);
        check_moments(rng, g, Out::U8, m, v);
        let (m, v) = uniform(65535.0);
        check_moments(rng, g, Out::U16, m, v);
        let (m, v) = uniform(u32::MAX as f64);
        check_moments(rng, g, Out::U32, m, v);
        if is_wide(rng) {
            let (m, v) = uniform(u64::MAX as f64);
            check_moments(rng, g, Out::U64, m, v);
        }
        for out in [Out::F32, Out::F64, Out::F16] {
            check_moments(rng, g, out, 0.5, 1.0 / 12.0);
        }
        check_moments(rng, g, Out::NormalF32(-1.0, 2.0), -1.0, 4.0);
        check_moments(rng, g, Out::NormalF64(3.0, 0.5), 3.0, 0.25);
        check_moments(rng, g, Out::NormalF16(0x3c00, 0x3800), 1.0, 0.25);
        check_moments(rng, g, Out::LogNormalF32(0.0, 0.5), ln_mean(0.0, 0.5), ln_var(0.0, 0.5));
        check_moments(rng, g, Out::LogNormalF64(0.5, 0.25), ln_mean(0.5, 0.25), ln_var(0.5, 0.25));
        check_moments(rng, g, Out::LogNormalF16(0, 0x3400), ln_mean(0.0, 0.25), ln_var(0.0, 0.25));
        for lambda in [0.5, 3.5, 100.0, 4000.0, 5000.0, 1e6] {
            check_moments(rng, g, Out::Poisson(lambda), lambda, lambda);
        }
        destroy(g);
    }
}

#[test]
fn discrete_distributions_live_in_device_memory() {
    if !context() {
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    let read = |p: *mut rocrand_discrete_distribution_st| {
        let mut h = rocrand_discrete_distribution_st {
            size: 0,
            offset: 0,
            alias: null_mut(),
            probability: null_mut(),
            cdf: null_mut(),
        };
        assert_eq!(unsafe { (d.cuMemcpy)(&mut h as *mut _ as u64, p as u64, size_of_val(&h)) }, 0);
        h
    };
    let array = |p: u64, n: usize| -> Vec<f64> {
        let mut v = vec![0.0; n];
        assert_eq!(unsafe { (d.cuMemcpy)(v.as_mut_ptr() as u64, p, n * 8) }, 0);
        v
    };
    unsafe {
        let mut dis = null_mut();
        assert_eq!(rocrand_create_discrete_distribution([1.0].as_ptr(), 0, 0, &mut dis), ROCRAND_STATUS_OUT_OF_RANGE);
        let p = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(rocrand_create_discrete_distribution(p.as_ptr(), 4, 10, &mut dis), ROCRAND_STATUS_SUCCESS);
        let h = read(dis);
        assert_eq!((h.size, h.offset), (4, 10));
        let cdf = array(h.cdf as u64, 4);
        assert!(cdf.iter().zip([0.1, 0.3, 0.6, 1.0]).all(|(a, b)| (a - b).abs() < 1e-15), "{cdf:?}");
        let probability = array(h.probability as u64, 4);
        let mut alias = [0u32; 4];
        assert_eq!((d.cuMemcpy)(alias.as_mut_ptr() as u64, h.alias as u64, 16), 0);
        // The alias table gives each value its probability back.
        let mut mass = [0.0; 4];
        for i in 0..4 {
            mass[i] += probability[i] / 4.0;
            mass[alias[i] as usize] += (1.0 - probability[i]) / 4.0;
        }
        assert!(mass.iter().zip([0.1, 0.2, 0.3, 0.4]).all(|(a, b)| (a - b).abs() < 1e-15), "{mass:?}");
        assert_eq!(rocrand_destroy_discrete_distribution(dis), ROCRAND_STATUS_SUCCESS);

        assert_eq!(rocrand_create_poisson_distribution(0.0, &mut dis), ROCRAND_STATUS_OUT_OF_RANGE);
        for lambda in [0.25, 20.0, 9000.0] {
            assert_eq!(rocrand_create_poisson_distribution(lambda, &mut dis), ROCRAND_STATUS_SUCCESS);
            let h = read(dis);
            let cdf = array(h.cdf as u64, h.size as usize);
            assert!((cdf[h.size as usize - 1] - 1.0).abs() < 1e-12);
            // The mean of the tabled distribution is lambda.
            let mean: f64 = (0..h.size as usize)
                .map(|i| (h.offset as usize + i) as f64 * (cdf[i] - if i == 0 { 0.0 } else { cdf[i - 1] }))
                .sum();
            assert!((mean - lambda).abs() < 1e-9 * lambda.max(1.0), "{lambda}: {mean}");
            assert_eq!(rocrand_destroy_discrete_distribution(dis), ROCRAND_STATUS_SUCCESS);
        }
    }
}

/// A Poisson table rewritten for a new lambda on a new stream waits for the generation still reading it on the old
/// one (queued behind a long generation there): the old stream's values are those of a generator used alone.
#[test]
fn poisson_table_rewrite_waits_for_the_old_stream() {
    if !context() {
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    let (mut a, mut b) = (null_mut(), null_mut());
    // CU_STREAM_NON_BLOCKING: no implicit ordering with the default stream.
    unsafe {
        assert_eq!((d.cuStreamCreate)(&mut a, 1), 0);
        assert_eq!((d.cuStreamCreate)(&mut b, 1), 0);
    }
    let (big, n) = (1usize << 24, 1usize << 16);
    let rng = ROCRAND_RNG_PSEUDO_PHILOX4_32_10;
    let g = create(rng, false);
    let (long, checked, other) = (upload(&vec![0u32; big]), upload(&vec![0u32; n]), upload(&vec![0u32; n]));
    unsafe {
        assert_eq!(rocrand_set_stream(g, a.cast()), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_generate_poisson(g, long as *mut u32, big, 3.0), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_generate_poisson(g, checked as *mut u32, n, 3.0), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_set_stream(g, b.cast()), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_generate_poisson(g, other as *mut u32, n, 900.0), ROCRAND_STATUS_SUCCESS);
    }
    let got: Vec<u32> = download(checked, n);
    free(long);
    free(other);
    destroy(g);
    let alone = create(rng, false);
    let (long, checked) = (upload(&vec![0u32; big]), upload(&vec![0u32; n]));
    unsafe {
        assert_eq!(rocrand_generate_poisson(alone, long as *mut u32, big, 3.0), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_generate_poisson(alone, checked as *mut u32, n, 3.0), ROCRAND_STATUS_SUCCESS);
    }
    let want: Vec<u32> = download(checked, n);
    free(long);
    destroy(alone);
    assert!(got == want, "the old stream's generation read the new lambda's table");
    unsafe {
        (d.cuStreamDestroy_v2)(a);
        (d.cuStreamDestroy_v2)(b);
    }
}

/// A generator of `rocrand_create_generator_host` runs in host functions of its stream: once the stream is done, its
/// values are those of a blocking host generator, Poisson tables rewritten in the stream's order included. (Each
/// lambda is new: as in rocRAND, whether the tables change is judged against the lambda of the last update to have
/// run, so going back to a lambda while another's update is pending reads that other's tables.)
#[test]
fn host_function_generators_are_blocking_ones_in_stream_order() {
    if !context() {
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    let outs =
        [Out::U32, Out::NormalF64(0.5, 2.0), Out::Poisson(3.5), Out::Poisson(700.0), Out::U8, Out::Poisson(12.0)];
    for rng in ALL {
        let blocking = create(rng, true);
        let want: Vec<Vec<u64>> = outs.iter().map(|&o| generate(blocking, true, o, 1000, 0).1).collect();
        destroy(blocking);
        let mut g = null_mut();
        assert_eq!(unsafe { rocrand_create_generator_host(&mut g, rng) }, ROCRAND_STATUS_SUCCESS);
        // 256-byte aligned outputs, as `generate`'s (where MT19937's host kernel writes every value).
        let mut buffers: Vec<Vec<u8>> = outs.iter().map(|_| vec![0u8; 8 * 1000 + 256]).collect();
        let start = |b: &Vec<u8>| b.as_ptr().align_offset(256);
        for (&o, b) in outs.iter().zip(&mut buffers) {
            let p = unsafe { b.as_mut_ptr().add(start(b)) };
            assert_eq!(unsafe { call(g, p, 1000, o) }, ROCRAND_STATUS_SUCCESS, "{rng}");
        }
        assert_eq!(unsafe { (d.cuCtxSynchronize)() }, 0);
        for ((&o, b), want) in outs.iter().zip(&buffers).zip(&want) {
            let size = o.size();
            let got: Vec<u64> = b[start(b)..start(b) + 1000 * size]
                .chunks(size)
                .map(|c| {
                    let mut w = [0u8; 8];
                    w[..size].copy_from_slice(c);
                    u64::from_le_bytes(w)
                })
                .collect();
            assert!(&got == want, "{rng} {o:?}");
        }
        destroy(g);
    }
}

/// libhiprand's `_ZTI13hiprandStatus` is the type information of hipRAND's `enum hiprandStatus`: a 16-byte
/// `std::type_info` (Itanium ABI: vtable, then the name) named `_ZTS13hiprandStatus`, "13hiprandStatus".
#[test]
fn hiprand_status_has_its_type_information() {
    unsafe extern "C" {
        fn zlocm_hiprand_status_type_info() -> *const [*const std::ffi::c_char; 2];
    }
    let info = unsafe { &*zlocm_hiprand_status_type_info() };
    let name = unsafe { std::ffi::CStr::from_ptr(info[1]) };
    assert_eq!(name.to_str(), Ok("13hiprandStatus"));
}
