//! Unit tests of `zlocm-ptx/src/memory.rs`, compiled as its `tests` module.

use super::*;

/// The packed format tables give each data format's component widths (LSB first) and element bytes.
#[test]
fn format_tables() {
    let width = |c: usize, f: u64| WIDTH >> (6 * (COMPONENT[c] >> (3 * f) & 7)) & 63;
    let widths = |f| (0..4).map(|c| width(c, f)).collect::<Vec<_>>();
    assert_eq!(widths(6), [11, 11, 10, 0]);
    assert_eq!(widths(7), [10, 11, 11, 0]);
    assert_eq!(widths(8), [2, 10, 10, 10]);
    assert_eq!(widths(9), [10, 10, 10, 2]);
    assert_eq!(widths(12), [16; 4]);
    assert_eq!(widths(13), [32, 32, 32, 0]);
    for f in 0..16 {
        let bytes = match BYTES >> (4 * f) & 15 {
            15 => 16,
            b => b,
        };
        assert_eq!(widths(f).iter().sum::<u64>(), 8 * bytes, "format {f}");
    }
}

#[test]
fn atomics_without_ptx_atomics() {
    assert_eq!(rmw("inc", true), Some((Rmw::Inc, true, false)));
    assert_eq!(rmw("inc", false), None);
    assert_eq!(rmw("min_num_f32", false), Some((Rmw::Min, false, true)));
    assert_eq!(rmw("atomic_barrier_arrive_b64", false), Some((Rmw::Arrive, true, false)));
    assert_eq!(rmw("add_u32", false), None);
}
