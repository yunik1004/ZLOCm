//! Unit tests of `zlocm-ir/src/lib.rs`, compiled as its `tests` module (private items in reach).

use super::*;

fn kernel(lds: u32) -> Kernel {
    Kernel { name: "k".into(), wave_size: 64, lds_bytes: lds, kernarg_bytes: 0 }
}

#[test]
fn lds_over_target_limit_is_refused_with_reason() {
    let caps = TargetCaps { name: "sm_86".into(), subgroup_size: 32, max_shared_per_block: 99 * 1024 };
    assert!(check_fits(&kernel(64 * 1024), &caps).is_ok());
    let err = check_fits(&kernel(160 * 1024), &caps).unwrap_err().to_string();
    assert!(err.contains("sm_86") && err.contains("163840"), "{err}");
}
