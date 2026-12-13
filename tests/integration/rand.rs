//! zlocm-rand against real rocRAND: every generator type, device and host, through the sequence of calls that made
//! tests/data/rand (gen.cpp there, on ROCm 7.2.4's librocrand host generators), outputs past 256-byte alignment and
//! outputs of millions of values (compared by hash) among them. A host generator runs rocRAND's host code, so all its
//! values must be the same bits. On the device, integers, uniforms and the table-driven Poisson must be the same bits;
//! normals and log-normals (CUDA's and the host's `sin`, `cos`, `log`, `exp` differ in the last bits) and the
//! normal-approximated Poisson within a rounding. Fails when there is no CUDA device.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "rand_common.rs"]
mod rand_common;

use rand_common::*;
use zlocm_rand::*;
use zlocm_rand_sys::rocrand_rng_type::*;
use zlocm_rand_sys::rocrand_status::*;

/// How a reference value may differ: not at all, by a relative tolerance, or by one (a rounded normal).
#[derive(Clone, Copy, Debug)]
enum Match {
    Exact,
    Close(f64),
    PlusMinusOne,
}

/// The pseudo-random sequence of gen.cpp: name, output, count, values skipped before the output.
fn pseudo_sequence() -> Vec<(&'static str, Out, usize, usize)> {
    vec![
        ("u32_a", Out::U32, 300, 0),
        ("u32_b", Out::U32, 300, 0),
        ("u8", Out::U8, 301, 0),
        ("u16", Out::U16, 301, 0),
        ("u64", Out::U64, 300, 0),
        ("f32", Out::F32, 301, 0),
        ("f64", Out::F64, 301, 0),
        ("f16", Out::F16, 301, 0),
        ("normal_f32", Out::NormalF32(0.5, 2.0), 301, 0),
        ("normal_f64", Out::NormalF64(0.5, 2.0), 301, 0),
        ("normal_f16", Out::NormalF16(0x3800, 0x4000), 301, 0),
        ("lognormal_f32", Out::LogNormalF32(0.25, 0.5), 301, 0),
        ("lognormal_f64", Out::LogNormalF64(0.25, 0.5), 301, 0),
        ("lognormal_f16", Out::LogNormalF16(0x3400, 0x3800), 301, 0),
        ("poisson_small", Out::Poisson(3.5), 301, 0),
        ("poisson_huge", Out::Poisson(5000.0), 301, 0),
        ("u8_off1", Out::U8, 301, 1),
        ("normal_f32_off1", Out::NormalF32(0.0, 1.0), 301, 1),
        ("u16_off1", Out::U16, 301, 1),
    ]
}

/// The tolerance of an output: single-precision Sobol normals go through rocRAND's approximate `erfinv`, whose
/// cancellation turns a contracted multiply-add (nvcc's default, as hipcc's for AMD devices) into a few 1e-4. Half
/// normals and log-normals are computed in half precision (`hlog`, `hsqrt`, `hsin`, `hcos`), as rocRAND's device
/// code on AMD GPUs computes them, and the references in single precision, as its host generators do. A host
/// generator's values are all exact.
fn tolerance(out: Out, quasi: bool, host: bool) -> Match {
    match out {
        _ if host => Match::Exact,
        Out::NormalF32(..) | Out::LogNormalF32(..) if quasi => Match::Close(1e-3),
        Out::NormalF32(..) | Out::LogNormalF32(..) => Match::Close(1e-5),
        Out::NormalF64(..) | Out::LogNormalF64(..) => Match::Close(1e-12),
        Out::NormalF16(..) | Out::LogNormalF16(..) => Match::Close(1e-2),
        Out::Poisson(l) if l > 4000.0 => Match::PlusMinusOne,
        _ => Match::Exact,
    }
}

/// Whether value `i` of `n` written `skip` values past a 256-byte aligned start is the head or tail of an MT19937
/// output of several values a functor call (bytes, shorts, halves, normals). rocRAND's host path of its short MT19937
/// kernel writes those from the output array of the eighth lane it emulates, which only the lanes holding the extra
/// vector fill (`generate_short_mt19937`: `is_extra_thread` is one flag for the eight lanes), so the reference holds
/// uninitialized stack bytes there. zlocm's host generator writes the device's values there, which
/// `mt19937_host_generator_gives_the_devices_values` checks.
fn mt19937_host_artifact(file: &str, out: Out, skip: usize, n: usize, i: usize) -> bool {
    let width = match out {
        Out::U8 => 4,
        Out::U16 | Out::F16 | Out::NormalF16(..) | Out::LogNormalF16(..) => 2,
        Out::NormalF32(..) | Out::NormalF64(..) | Out::LogNormalF32(..) | Out::LogNormalF64(..) => 2,
        _ => 1,
    };
    let head = ((width - skip % width) % width).min(n);
    let tail = (n - head) % width;
    file == "mt19937.txt" && (i < head || i >= n - tail)
}

/// Compares a generated line to the reference's; the number of values that differ beyond the tolerance (exact ones
/// must all match, the others may differ in a few values where a rounding falls the other way). `skip` is the
/// values the output starts past a 256-byte aligned address.
fn compare(
    file: &str,
    name: &str,
    out: Out,
    host: bool,
    (got, skip): ((u32, Vec<u64>), usize),
    want: &(u32, Vec<u64>),
) {
    let quasi = file.contains("sobol");
    assert_eq!(got.0, want.0, "{file} {name}: status");
    if want.0 != ROCRAND_STATUS_SUCCESS {
        return;
    }
    let (g, w) = (values(out, &got.1), values(out, &want.1));
    assert_eq!(g.len(), w.len(), "{file} {name}: count");
    let bad: Vec<usize> = (0..g.len())
        .filter(|&i| match tolerance(out, quasi, host) {
            Match::Exact => got.1[i] != want.1[i],
            Match::Close(t) => (g[i] - w[i]).abs() > t * (1.0 + w[i].abs()),
            Match::PlusMinusOne => (g[i] - w[i]).abs() > 1.0,
        })
        .filter(|&i| !mt19937_host_artifact(file, out, skip, g.len(), i))
        .collect();
    assert!(
        bad.is_empty(),
        "{file} {name}: {} of {} differ, first at {}: {:x} want {:x}",
        bad.len(),
        g.len(),
        bad[0],
        got.1[bad[0]],
        want.1[bad[0]]
    );
}

/// The 64-bit FNV-1a hash of values' bytes (gen.cpp's, for its big_* lines).
fn fnv1a(values: &[u64], size: usize) -> u64 {
    values
        .iter()
        .flat_map(|v| v.to_le_bytes().into_iter().take(size))
        .fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}

/// Compares a generated output of exact values to a reference line holding its hash.
fn compare_hash(file: &str, name: &str, got: (u32, Vec<u64>), want: &(u32, Vec<u64>)) {
    assert_eq!(got.0, want.0, "{file} {name}: status");
    if want.0 == ROCRAND_STATUS_SUCCESS {
        let size = if name.contains("f64") {
            8
        } else if name.contains("u8") {
            1
        } else {
            4
        };
        assert_eq!(fnv1a(&got.1, size), want.1[0], "{file} {name}: hash of {} values", got.1.len());
    }
}

fn check_pseudo(file: &str, rng: u32, host: bool) {
    let want = reference(file);
    let g = create(rng, host);
    assert_eq!(unsafe { rocrand_set_seed(g, 0x0123456789abcdef) }, ROCRAND_STATUS_SUCCESS);
    for (name, out, n, skip) in pseudo_sequence() {
        compare(file, name, out, host, (generate(g, host, out, n, skip), skip), &want[name]);
    }
    destroy(g);

    let g = create(rng, host);
    compare(file, "default_u32", Out::U32, host, (generate(g, host, Out::U32, 300, 0), 0), &want["default_u32"]);
    destroy(g);
    for (name, offset) in [("offset_u32", 12345), ("offset_big_u32", 1000000007)] {
        // Without an offset, both are seed 42's numbers.
        if name == "offset_big_u32" && rng == ROCRAND_RNG_PSEUDO_MT19937 {
            continue;
        }
        let g = create(rng, host);
        unsafe {
            assert_eq!(rocrand_set_seed(g, 42), ROCRAND_STATUS_SUCCESS);
            // MTGP32 and MT19937 take no offset (and gen.cpp generates on, from the seed alone).
            let status = rocrand_set_offset(g, offset);
            let no_offset = matches!(rng, ROCRAND_RNG_PSEUDO_MTGP32 | ROCRAND_RNG_PSEUDO_MT19937);
            assert_eq!(status, if no_offset { ROCRAND_STATUS_TYPE_ERROR } else { ROCRAND_STATUS_SUCCESS });
        }
        compare(file, name, Out::U32, host, (generate(g, host, Out::U32, 300, 0), 0), &want[name]);
        destroy(g);
    }
    let g = create(rng, host);
    assert_eq!(unsafe { rocrand_set_seed(g, 7) }, ROCRAND_STATUS_SUCCESS);
    compare_hash(file, "big_u32", generate(g, host, Out::U32, 5300001, 0), &want["big_u32"]);
    compare(file, "after_big_u32", Out::U32, host, (generate(g, host, Out::U32, 300, 0), 0), &want["after_big_u32"]);
    compare_hash(file, "big_f64", generate(g, host, Out::F64, 5300001 / 2, 0), &want["big_f64"]);
    compare(file, "after_big_u8", Out::U8, host, (generate(g, host, Out::U8, 300, 1), 1), &want["after_big_u8"]);
    destroy(g);

    let g = create(rng, host);
    let seed = 11u128 | (22 << 32) | (33 << 64) | (44 << 96);
    let s = unsafe { rocrand_set_seed_uint4(g, seed) };
    if s == ROCRAND_STATUS_SUCCESS {
        compare(file, "uint4_u32", Out::U32, host, (generate(g, host, Out::U32, 300, 0), 0), &want["uint4_u32"]);
    } else {
        assert_eq!(s, want["uint4_u32"].0, "{file} uint4_u32: status");
    }
    destroy(g);
}

/// MT19937's host generator gives the device generator's values at every position of gen.cpp's pseudo-random
/// sequence, the heads and tails of outputs of several values a call included (exact, or within the device's
/// tolerance where the device's math differs from the host's).
#[test]
fn mt19937_host_generator_gives_the_devices_values() {
    if !context() {
        return;
    }
    let rng = ROCRAND_RNG_PSEUDO_MT19937;
    let (gh, gd) = (create(rng, true), create(rng, false));
    for g in [gh, gd] {
        assert_eq!(unsafe { rocrand_set_seed(g, 0x0123456789abcdef) }, ROCRAND_STATUS_SUCCESS);
    }
    let mut sequence = pseudo_sequence();
    // outputs of several values a call starting past every alignment, and short ones (head and tail only)
    sequence.extend([
        ("u8_off3", Out::U8, 301, 3),
        ("u16_short", Out::U16, 1, 1),
        ("normal_f64_3", Out::NormalF64(0.0, 1.0), 3, 1),
    ]);
    for (name, out, n, skip) in sequence {
        let want = generate(gd, false, out, n, skip);
        compare("mt19937 device", name, out, false, (generate(gh, true, out, n, skip), skip), &want);
    }
    destroy(gh);
    destroy(gd);
}

/// The quasi-random sequence of gen.cpp, on 3 dimensions.
fn check_quasi(file: &str, rng: u32, host: bool, sequence: &[(&str, Out)]) {
    let want = reference(file);
    let g = create(rng, host);
    assert_eq!(unsafe { rocrand_set_quasi_random_generator_dimensions(g, 3) }, ROCRAND_STATUS_SUCCESS);
    for &(name, out) in sequence {
        compare(file, name, out, host, (generate(g, host, out, 300, 0), 0), &want[name]);
    }
    destroy(g);
    let g = create(rng, host);
    unsafe {
        assert_eq!(rocrand_set_quasi_random_generator_dimensions(g, 3), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_set_offset(g, 5), ROCRAND_STATUS_SUCCESS);
    }
    compare(file, "offset_u32", Out::U32, host, (generate(g, host, Out::U32, 300, 0), 0), &want["offset_u32"]);
    destroy(g);
    let g = create(rng, host);
    assert_eq!(unsafe { rocrand_set_quasi_random_generator_dimensions(g, 7) }, ROCRAND_STATUS_SUCCESS);
    compare_hash(file, "big_u32", generate(g, host, Out::U32, 7 * 600001, 0), &want["big_u32"]);
    compare_hash(file, "big_u8_off1", generate(g, host, Out::U8, 7 * 600001, 1), &want["big_u8_off1"]);
    destroy(g);
}

const PSEUDO: [(&str, u32); 11] = [
    ("xorwow.txt", ROCRAND_RNG_PSEUDO_XORWOW),
    ("mrg32k3a.txt", ROCRAND_RNG_PSEUDO_MRG32K3A),
    ("philox4x32_10.txt", ROCRAND_RNG_PSEUDO_PHILOX4_32_10),
    ("mtgp32.txt", ROCRAND_RNG_PSEUDO_MTGP32),
    ("mt19937.txt", ROCRAND_RNG_PSEUDO_MT19937),
    ("mrg31k3p.txt", ROCRAND_RNG_PSEUDO_MRG31K3P),
    ("lfsr113.txt", ROCRAND_RNG_PSEUDO_LFSR113),
    ("threefry2x32_20.txt", ROCRAND_RNG_PSEUDO_THREEFRY2_32_20),
    ("threefry2x64_20.txt", ROCRAND_RNG_PSEUDO_THREEFRY2_64_20),
    ("threefry4x32_20.txt", ROCRAND_RNG_PSEUDO_THREEFRY4_32_20),
    ("threefry4x64_20.txt", ROCRAND_RNG_PSEUDO_THREEFRY4_64_20),
];

const QUASI: [(&str, u32); 4] = [
    ("sobol32.txt", ROCRAND_RNG_QUASI_SOBOL32),
    ("scrambled_sobol32.txt", ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL32),
    ("sobol64.txt", ROCRAND_RNG_QUASI_SOBOL64),
    ("scrambled_sobol64.txt", ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64),
];

#[test]
fn pseudo_random_generators_match_rocrand_on_the_device() {
    if !context() {
        return;
    }
    for (file, rng) in PSEUDO {
        check_pseudo(file, rng, false);
    }
}

#[test]
fn pseudo_random_host_generators_match_rocrand() {
    if !context() {
        return;
    }
    for (file, rng) in PSEUDO {
        check_pseudo(file, rng, true);
    }
}

/// The quasi-random sequence of gen.cpp.
fn sobol_sequence() -> Vec<(&'static str, Out)> {
    vec![
        ("u32_a", Out::U32),
        ("u32_b", Out::U32),
        ("u8", Out::U8),
        ("u16", Out::U16),
        ("u64", Out::U64),
        ("f32", Out::F32),
        ("f64", Out::F64),
        ("f16", Out::F16),
        ("normal_f32", Out::NormalF32(0.5, 2.0)),
        ("normal_f64", Out::NormalF64(0.5, 2.0)),
        ("normal_f16", Out::NormalF16(0x3800, 0x4000)),
        ("lognormal_f32", Out::LogNormalF32(0.25, 0.5)),
        ("lognormal_f64", Out::LogNormalF64(0.25, 0.5)),
        ("lognormal_f16", Out::LogNormalF16(0x3400, 0x3800)),
        ("poisson_small", Out::Poisson(3.5)),
        ("poisson_huge", Out::Poisson(5000.0)),
    ]
}

#[test]
fn sobol_generators_match_rocrand() {
    if !context() {
        return;
    }
    for host in [false, true] {
        for (file, rng) in QUASI {
            check_quasi(file, rng, host, &sobol_sequence());
        }
    }
}

#[test]
fn tables_are_rocrands() {
    let want = reference("tables.txt");
    let check = |name: &str, table: &[u64]| {
        assert_eq!(table[..4], want[&format!("{name}_head")].1[..], "{name} head");
        assert_eq!(table[table.len() - 4..], want[&format!("{name}_tail")].1[..], "{name} tail");
    };
    let widen = |t: &[u32]| t.iter().map(|&v| u64::from(v)).collect::<Vec<_>>();
    let (mut c32, mut c64) = (std::ptr::null(), std::ptr::null());
    unsafe {
        assert_eq!(rocrand_get_scramble_constants32(&mut c32), ROCRAND_STATUS_SUCCESS);
        assert_eq!(rocrand_get_scramble_constants64(&mut c64), ROCRAND_STATUS_SUCCESS);
        check("c32", &widen(std::slice::from_raw_parts(c32, 20000)));
        check("c64", std::slice::from_raw_parts(c64, 20000));
    }
    if !context() {
        return;
    }
    use zlocm_rand_sys::rocrand_direction_vector_set::*;
    for (name, set) in
        [("dv32", ROCRAND_DIRECTION_VECTORS_32_JOEKUO6), ("sdv32", ROCRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6)]
    {
        let mut v = std::ptr::null();
        assert_eq!(unsafe { rocrand_get_direction_vectors32(&mut v, set) }, ROCRAND_STATUS_SUCCESS);
        check(name, &widen(unsafe { std::slice::from_raw_parts(v, 20000 * 32) }));
    }
    for (name, set) in
        [("dv64", ROCRAND_DIRECTION_VECTORS_64_JOEKUO6), ("sdv64", ROCRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6)]
    {
        let mut v = std::ptr::null();
        assert_eq!(unsafe { rocrand_get_direction_vectors64(&mut v, set) }, ROCRAND_STATUS_SUCCESS);
        check(name, unsafe { std::slice::from_raw_parts(v, 20000 * 64) });
    }
}
