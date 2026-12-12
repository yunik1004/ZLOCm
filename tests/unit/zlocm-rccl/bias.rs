use super::*;

#[test]
fn average_and_premultiplied_sums_add_the_bias() {
    let ops: Vec<&str> = (0..7).map(combine).collect();
    assert_eq!(ops, ["sum", "prod", "max", "min", "sum", "sum", "sum"]);
}

#[test]
fn every_type_has_a_kernel_per_operation() {
    let (common, fp8) = (ptx(0..=9, "sm_80"), ptx(10..=11, "sm_89"));
    assert_eq!(common.matches(".visible .entry").count(), 40);
    assert_eq!(fp8.matches(".visible .entry").count(), 8);
    assert!(common.contains("bias_9_max(") && fp8.contains("bias_11_sum("));
    assert!(body(12, "sum").is_none());
    // Each element is addressed by its size: 8 bytes for 64-bit integers, 1 for fp8.
    assert!(ptx(4..=4, "sm_80").contains("mul.lo.u64 %rd7, %rd4, 8;"));
    assert!(fp8.contains("mul.lo.u64 %rd7, %rd4, 1;"));
}

#[test]
fn a_simulated_group_end_closes_the_group_and_drops_its_biases() {
    let b = || Bias {
        recv: std::ptr::null_mut(),
        acc: std::ptr::null(),
        count: 1,
        datatype: 7,
        op: 0,
        comm: std::ptr::null_mut(),
        stream: std::ptr::null_mut(),
        ctx: std::ptr::null_mut(),
        kernel: std::ptr::null_mut(),
    };
    group_started();
    group_started();
    // SAFETY: inside a group nothing is launched.
    assert_eq!(unsafe { after(b(), result::SUCCESS) }, result::SUCCESS);
    assert_eq!(group_state(), (2, 1));
    // The inner end keeps the bias for the outer one; a failed simulation (an uninitialized `simInfo`) still ends
    // the group, as NCCL's depth drops before its checks.
    assert_eq!(group_simulated(result::SUCCESS), result::SUCCESS);
    assert_eq!(group_state(), (1, 1));
    assert_eq!(group_simulated(result::INVALID_ARGUMENT), result::INVALID_ARGUMENT);
    assert_eq!(group_state(), (0, 0));
    // Outside a group (NCCL's invalid usage) nothing changes.
    assert_eq!(group_simulated(result::INVALID_USAGE), result::INVALID_USAGE);
    assert_eq!(group_state(), (0, 0));
}
