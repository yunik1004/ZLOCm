//! Compiles `cu/*.cu` into `rand.fatbin`, and turns MT19937's jump table (`rocrand_h_mt19937_jump` of rocRAND's
//! `cu/src/rocrand_mt19937_precomputed.cpp`, vendored unchanged) into `mt19937_jump.bin`: its numbers in order, each
//! as four little-endian bytes, which the library uploads for MT19937's jump-ahead kernel as rocRAND does.

use std::path::PathBuf;

/// The table's size: `mt19937_jumps_count * mt19937_p_size` of `rocrand_mt19937_precomputed.h`.
const JUMP_WORDS: usize = (256 - 1) * 2 * 624;

fn main() {
    zlocm_kernels_build::compile("cu");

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
