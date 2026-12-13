use super::*;

#[test]
fn average_and_premultiplied_sums_add_the_bias() {
    let ops: Vec<&str> = (0..7).map(combine).collect();
    assert_eq!(ops, ["sum", "prod", "max", "min", "sum", "sum", "sum"]);
}

#[test]
fn every_type_has_a_kernel_per_operation() {
    let (common, fp8) = (ptx(0..=9, "sm_80"), crate::fp8::ptx());
    assert_eq!(common.matches(".visible .entry").count(), 40);
    assert_eq!(fp8.matches(".visible .entry").count(), 8);
    assert!(common.contains("bias_9_max(") && fp8.contains("fp8_e5m2_sum("));
    // fp8's kernels are `fp8`'s.
    assert!(body(10, "sum").is_none() && body(12, "sum").is_none());
    // Each element is addressed by its size: 8 bytes for 64-bit integers.
    assert!(ptx(4..=4, "sm_80").contains("mul.lo.u64 %rd7, %rd4, 8;"));
}

#[test]
fn a_simulated_group_end_closes_the_group_and_drops_its_biases() {
    let b = || Bias {
        params: [0; 8],
        nparams: 3,
        count: 1,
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

#[test]
fn a_failure_noted_in_a_group_is_its_outermost_ends_result() {
    group_started();
    group_started();
    note_comm(0x1000 as ncclComm_t);
    fail_group(result::INVALID_USAGE);
    fail_group(result::INTERNAL_ERROR);
    assert_eq!(group_comm(), Some(0x1000 as ncclComm_t));
    // The inner end is NCCL's; the outermost's error is the first noted, NCCL's group having been made to fail.
    assert_eq!(group_ended(result::SUCCESS), result::SUCCESS);
    assert_eq!(group_ended(result::INVALID_ARGUMENT), result::INVALID_USAGE);
    assert_eq!((group_state(), group_comm()), ((0, 0), None));
    // An error NCCL found earlier in the group is its answer.
    group_started();
    fail_group(result::INVALID_USAGE);
    assert_eq!(group_ended(result::SYSTEM_ERROR), result::SYSTEM_ERROR);
    // Outside a group nothing is noted.
    note_comm(0x1000 as ncclComm_t);
    assert_eq!(group_comm(), None);
}
