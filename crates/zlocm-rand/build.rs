//! Compiles `cu/*.cu` into `rand.fatbin`, and turns MT19937's jump table (`rocrand_h_mt19937_jump` of rocRAND's
//! `cu/src/rocrand_mt19937_precomputed.cpp`, vendored unchanged) into `mt19937_jump.bin`: its numbers in order, each
//! as four little-endian bytes, which the library uploads for MT19937's jump-ahead kernel as rocRAND does; and
//! makes rocRAND's four Sobol direction vector tables (`sobol{32,64}.bin`, `scrambled_sobol{32,64}.bin`) from Joe and
//! Kuo's direction numbers (`data/new-joe-kuo-6.21201`, their first 20000 dimensions) as rocRAND's
//! `tools/sobol{32,64}_direction_vector_generator.cpp` and `tools/scrambled_sobol{32,64}_direction_vector_generator.cpp`
//! make `library/src/rocrand_*sobol*_precomputed.bin`.

use std::path::PathBuf;

/// The table's size: `mt19937_jumps_count * mt19937_p_size` of `rocrand_mt19937_precomputed.h`.
const JUMP_WORDS: usize = (256 - 1) * 2 * 624;

/// Dimensions of rocRAND's Sobol tables (`SOBOL_DIM` of `tools/sobol_utils.hpp`).
const SOBOL_DIM: usize = 20000;

/// One dimension's direction numbers (`sobol_set` of `tools/sobol_utils.hpp`).
struct SobolSet {
    s: u32,
    a: u32,
    m: Vec<u64>,
}

/// The first `SOBOL_DIM` sets of Joe and Kuo's file, after its header line (`read_sobol_set`).
fn read_sobol_sets(text: &str) -> Vec<SobolSet> {
    let mut words = text
        .lines()
        .skip(1)
        .flat_map(str::split_whitespace)
        .map(|w| w.parse::<u64>().unwrap_or_else(|e| panic!("{w:?}: {e}")));
    let mut next = || words.next().expect("the file has every dimension");
    (0..SOBOL_DIM)
        .map(|_| {
            let (_d, s, a) = (next(), next() as u32, next() as u32);
            SobolSet { s, a, m: (0..s).map(|_| next()).collect() }
        })
        .collect()
}

/// `init_direction_vectors` of `tools/sobol_utils.hpp`, for `bits`-bit vectors in `u64`s (masked to `bits`).
fn direction_vectors(sets: &[SobolSet], bits: u32) -> Vec<u64> {
    let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
    let shift_adjust = bits - 1;
    let n = bits as usize;
    let mut out = vec![0u64; SOBOL_DIM * n];
    for (j, v) in out[..n].iter_mut().enumerate() {
        *v = 1u64 << (shift_adjust - j as u32);
    }
    for i in 1..SOBOL_DIM {
        let set = &sets[i - 1];
        let s = set.s as usize;
        let d = &mut out[i * n..(i + 1) * n];
        for (j, (v, &m)) in d.iter_mut().zip(&set.m).enumerate() {
            *v = (m << (shift_adjust - j as u32)) & mask;
        }
        for j in s..n {
            d[j] = d[j - s] ^ (d[j - s] >> s);
            for k in 1..s {
                d[j] ^= ((u64::from(set.a) >> (s - 1 - k)) & 1) * d[j - k];
            }
        }
    }
    out
}

/// Writes the tables of `bits`-bit vectors: plain, and scrambled (each plus `offset`, wrapping, as
/// `write_matrix_with_offset` does), as little-endian words.
fn write_sobol(out: &std::path::Path, sets: &[SobolSet], bits: u32, offset: u64) {
    let vectors = direction_vectors(sets, bits);
    let bytes = |add: u64| -> Vec<u8> {
        vectors
            .iter()
            .flat_map(|&v| {
                let v = v.wrapping_add(add);
                if bits == 32 { (v as u32).to_le_bytes().to_vec() } else { v.to_le_bytes().to_vec() }
            })
            .collect()
    };
    for (name, add) in [(format!("sobol{bits}.bin"), 0), (format!("scrambled_sobol{bits}.bin"), offset)] {
        let path = out.join(name);
        std::fs::write(&path, bytes(add)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}

/// Compiles the host generators (`host/host.cpp` with rocRAND's sources) into the static library, as rocRAND's host
/// code is compiled: by the host compiler, optimized, without assertions, for the baseline x86-64 (no FMA, so no
/// contraction of a product and a sum). The C++ runtime is not linked: the code takes no exceptions, run-time type
/// information or streams.
fn compile_host(manifest: &std::path::Path) {
    let host = manifest.join("host");
    println!("cargo:rerun-if-changed={}", host.display());
    for entry in walk(&host) {
        println!("cargo:rerun-if-changed={}", entry.display());
    }
    println!("cargo:rerun-if-env-changed=CUDA_PATH");
    let cuda = std::env::var_os("CUDA_PATH").map_or_else(|| PathBuf::from("/usr/local/cuda"), PathBuf::from);
    cc::Build::new()
        .cpp(true)
        .cpp_link_stdlib(None)
        .std("c++17")
        .opt_level(2)
        .define("NDEBUG", None)
        .flag("-fno-exceptions")
        .flag("-fno-rtti")
        .flag_if_supported("-Wno-deprecated-declarations")
        .flag_if_supported("-Wno-unknown-pragmas")
        .flag_if_supported("-Wno-sequence-point")
        .flag_if_supported("-Wno-array-bounds")
        .flag_if_supported("-Wno-unused-parameter")
        .include(&host)
        .include(manifest.join("cu"))
        .include(cuda.join("include"))
        .file(host.join("host.cpp"))
        .compile("zlocm_rand_host");
}

/// Compiles hipRAND's run-time type information (`hiprand/typeinfo.cpp`), linked with the C++ runtime, whose
/// type-information classes it takes (libstdc++, which librocrand and libhiprand then need, as rocRAND's and
/// hipRAND's do).
fn compile_typeinfo(manifest: &std::path::Path) {
    let src = manifest.join("hiprand/typeinfo.cpp");
    println!("cargo:rerun-if-changed={}", src.display());
    cc::Build::new().cpp(true).cpp_link_stdlib("stdc++").std("c++17").file(src).compile("zlocm_rand_typeinfo");
}

/// The files under `dir`.
fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

fn main() {
    zlocm_kernels_build::compile_with("cu", &["../zlocm-kernels/cu"]);

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo"));
    compile_host(&manifest);
    compile_typeinfo(&manifest);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("run by cargo"));
    let joe_kuo = manifest.join("data/new-joe-kuo-6.21201");
    println!("cargo:rerun-if-changed={}", joe_kuo.display());
    let text = std::fs::read_to_string(&joe_kuo).unwrap_or_else(|e| panic!("{}: {e}", joe_kuo.display()));
    let sets = read_sobol_sets(&text);
    // The offsets of `scrambled_sobol{32,64}_direction_vector_generator.cpp`.
    write_sobol(&out_dir, &sets, 32, 640000);
    write_sobol(&out_dir, &sets, 64, 1280000);

    let source = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo"))
        .join("cu/src/rocrand_mt19937_precomputed.cpp");
    println!("cargo:rerun-if-changed={}", source.display());
    let text = std::fs::read_to_string(&source).unwrap_or_else(|e| panic!("{}: {e}", source.display()));
    let start = text.find("] = {").expect("the table's initializer") + 5;
    let end = start + text[start..].find("};").expect("the initializer's end");
    let words: Vec<u32> = text[start..end]
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches(['U', 'u']).parse().unwrap_or_else(|e| panic!("{s:?}: {e}")))
        .collect();
    assert_eq!(words.len(), JUMP_WORDS, "rocrand_h_mt19937_jump's size");
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("run by cargo")).join("mt19937_jump.bin");
    std::fs::write(&out, bytes).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
