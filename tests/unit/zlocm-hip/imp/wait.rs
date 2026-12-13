use super::*;

#[test]
fn cuda_waits_where_its_condition_is_hips() {
    let full = u32::MAX as u64;
    assert!(native(hipStreamWaitValueEq, full, full) && native(hipStreamWaitValueNor, full, full));
    assert!(native(hipStreamWaitValueAnd, 0xff, full));
    assert!(!native(hipStreamWaitValueEq, 0xff, full) && !native(hipStreamWaitValueNor, 0xff, full));
    // CUDA's greater-or-equal is cyclic, HIP's unsigned.
    assert!(!native(hipStreamWaitValueGte, full, full));
}

#[test]
fn the_kernels_poll_each_width() {
    let p = ptx();
    assert!(p.contains(".entry wait32(") && p.contains(".entry wait64("));
    assert!(p.contains("ld.relaxed.sys.global.u64"));
    // Writes to managed memory, which CUDA's stream writes refuse.
    assert!(p.contains(".entry write32(") && p.contains(".entry write64(") && p.contains("st.relaxed.sys.global.u64"));
}
