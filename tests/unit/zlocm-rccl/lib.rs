use super::*;

#[test]
fn results_past_rccls_are_internal_errors() {
    assert_eq!(from_nccl(result::SUCCESS), result::SUCCESS);
    assert_eq!(from_nccl(result::IN_PROGRESS), result::IN_PROGRESS);
    // ncclTimeout, which RCCL 2.27 does not have.
    assert_eq!(from_nccl(8), result::INTERNAL_ERROR);
    assert_eq!(from_nccl(-1), result::INTERNAL_ERROR);
}

#[test]
fn element_sizes_follow_the_data_types() {
    let sizes: Vec<Option<usize>> = (0..13).map(element_bytes).collect();
    let want = [1, 1, 4, 4, 8, 8, 2, 4, 8, 2, 1, 1].map(Some);
    assert_eq!(&sizes[..12], &want);
    assert_eq!(sizes[12], None);
}

#[test]
fn algorithm_and_protocol_names() {
    let mut name = std::ptr::null();
    let named = |r, name: *const c_char| (r, unsafe { CStr::from_ptr(name) }.to_str().unwrap().to_string());
    assert_eq!(named(unsafe { rcclGetAlgoName(1, &mut name) }, name), (result::SUCCESS, "Ring".into()));
    assert_eq!(named(unsafe { rcclGetAlgoName(8, &mut name) }, name), (result::SUCCESS, "MSCCL".into()));
    assert_eq!(named(unsafe { rcclGetProtocolName(2, &mut name) }, name), (result::SUCCESS, "Simple".into()));
    assert_eq!(unsafe { rcclGetAlgoName(10, &mut name) }, result::INVALID_ARGUMENT);
    assert_eq!(unsafe { rcclGetProtocolName(-1, &mut name) }, result::INVALID_ARGUMENT);
    assert_eq!(unsafe { rcclGetProtocolName(0, std::ptr::null_mut()) }, result::INVALID_ARGUMENT);
}
