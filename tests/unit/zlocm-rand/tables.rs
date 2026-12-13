use super::*;

#[test]
fn mt19937_is_the_standard_one() {
    // The C++ standard's check: the 10000th output of a default-constructed std::mt19937.
    assert_eq!(Mt19937::default().nth(9999), Some(4123659995));
}

#[test]
fn scramble_constants_are_rocrands() {
    let c32 = constants32();
    assert_eq!(c32.len(), DIMENSIONS);
    assert_eq!(c32[..4], [0xd091bb5c, 0x22ae9ef6, 0xe7e1faee, 0xd5c31f79]);
    assert_eq!(c32[DIMENSIONS - 4..], [0x76cb8bc3, 0xac7d2f07, 0x78283cae, 0xaaaa2bc1]);
    let c64 = constants64();
    assert_eq!(c64[..2], [0xd091bb5c22ae9ef6, 0xe7e1faeed5c31f79]);
    assert_eq!(c64[DIMENSIONS - 1], 0xbaa57b945eb14241);
}

/// The 64-bit FNV-1a hash of bytes.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}

#[test]
fn direction_vectors_are_rocrands_bit_for_bit() {
    // The hashes of rocRAND 7.2.4's library/src/rocrand_{,scrambled_}sobol{32,64}_precomputed.bin, the bytes of its
    // exported tables.
    assert_eq!(rocrand_h_sobol32_direction_vectors.0.len(), DIMENSIONS * 32 * 4);
    assert_eq!(rocrand_h_sobol64_direction_vectors.0.len(), DIMENSIONS * 64 * 8);
    assert_eq!(fnv1a(&rocrand_h_sobol32_direction_vectors.0), 0x977d0241e3974985);
    assert_eq!(fnv1a(&rocrand_h_scrambled_sobol32_direction_vectors.0), 0xa9fd58b1a3a42ad6);
    assert_eq!(fnv1a(&rocrand_h_sobol64_direction_vectors.0), 0xd1d26f6f25e5d2f2);
    assert_eq!(fnv1a(&rocrand_h_scrambled_sobol64_direction_vectors.0), 0x5906e009fc411b6a);
    assert_eq!(mt19937_jump().len(), (256 - 1) * 2 * 624);
    assert_eq!(rocrand_h_sobol32_direction_vectors.0.as_ptr() as usize % 256, 0, "aligned as rocRAND's .S files");
    assert_eq!(size_of_val(&rocrand_h_mt19937_jump), size_of_val(mt19937_jump()), "the C array's exact size");
}
