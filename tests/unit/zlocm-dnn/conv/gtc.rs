//! `conv::gtc`: the magic division the kernels' arguments carry, the macro-tile choice, and the generated config
//! table against the shipped code objects.

use super::*;

#[test]
fn magic_divides() {
    for d in [1usize, 2, 3, 5, 7, 9, 16, 90, 255, 1000, 65535, 1 << 20] {
        let (m, s) = magic(d);
        for n in [0u64, 1, 2, 3, 89, 90, 91, 1000, 65536, 1 << 24, 0x7fff_ffff] {
            let q = (((m as u64 * n) >> 32) + n) >> s;
            assert_eq!(q, n / d as u64, "{n} / {d}");
        }
    }
    assert_eq!(pack([1, 2, 3, 4]), 0x0403_0201);
}

#[test]
fn macro_tile_prefers_exact_then_least_padding() {
    let tiles = [(128, 128, 16), (64, 32, 32), (32, 64, 32)];
    assert_eq!(macro_tile(256, 256, 64, &tiles), (128, 128, 16));
    // M = 96: the first tile dividing M, N and K is the last; with K = 8 none divides K.
    assert_eq!(macro_tile(96, 64, 32, &tiles), (32, 64, 32));
    assert_eq!(macro_tile(64, 64, 8, &tiles), (0, 0, 0));
}

#[test]
fn log2_splits_and_max_gks() {
    assert_eq!(log2_splits(100, 1200, 64, 1, 16, 8), 2);
    assert_eq!(log2_splits(700, 1200, 64, 1, 16, 8), 0);
    assert_eq!(max_gks(64, 16, 8), 2);
    assert_eq!(max_gks(48, 16, 8), 0);
    assert_eq!(max_gks(1 << 20, 1, 8), 8);
}

/// Every config of the lists names a code object of the archive, as listed and, split, as the heuristics name it.
#[test]
fn every_listed_kernel_is_shipped() {
    let has = |c: &Cfg, dir: Dir| super::super::asm::object(&format!("{}.s", c.name(dir))).is_some();
    for (list, dir) in [(&FWD[..], Dir::Fwd), (&BWD[..], Dir::BwdData), (&WRW[..], Dir::BwdFilter)] {
        for c in list {
            assert!(has(c, dir), "{}", c.name(dir));
        }
    }
    let c = FWD[0];
    assert_eq!(
        c.name(Dir::Fwd),
        "igemm_fwd_gtcx35_nhwc_fp32_bx0_ex1_bt256x64x16_wt32x32x2_ws1x1_wr2x2_ta1x4x4x1_1x4x1x64_tb1x4x1x1_1x4x1x64"
    );
}
