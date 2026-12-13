use super::*;

#[test]
fn results_past_rccls_are_mapped() {
    assert_eq!(from_nccl(result::SUCCESS), result::SUCCESS);
    assert_eq!(from_nccl(result::IN_PROGRESS), result::IN_PROGRESS);
    // ncclTimeout, which RCCL 2.27 does not have: a peer that did not answer, RCCL's remote error.
    assert_eq!(from_nccl(8), result::REMOTE_ERROR);
    assert_eq!(from_nccl(9), result::INTERNAL_ERROR);
    assert_eq!(from_nccl(-1), result::INTERNAL_ERROR);
}

#[test]
fn version_and_error_texts_are_rccls_without_nccl() {
    let mut v = 0;
    assert_eq!(unsafe { ncclGetVersion(&mut v) }, result::SUCCESS);
    assert_eq!(v, 22707);
    assert_eq!(unsafe { ncclGetVersion(std::ptr::null_mut()) }, result::INVALID_ARGUMENT);
    let text = |r| unsafe { CStr::from_ptr(ncclGetErrorString(r)) }.to_str().unwrap().to_string();
    assert_eq!(text(0), "no error");
    assert_eq!(text(5), "invalid usage (run with NCCL_DEBUG=WARN for details)");
    assert_eq!(text(7), "NCCL operation in progress");
    assert_eq!(text(8), "unknown result code");
}

#[test]
fn windows_register_nothing_as_on_rocm() {
    let mut win = std::ptr::dangling_mut::<c_void>();
    let r = unsafe { ncclCommWindowRegister(std::ptr::null_mut(), std::ptr::null_mut(), 4096, &mut win, 0) };
    assert_eq!((r, win), (result::SUCCESS, std::ptr::null_mut()));
    assert_eq!(unsafe { ncclCommWindowDeregister(std::ptr::null_mut(), win) }, result::SUCCESS);
}

#[test]
fn rccl_only_settings_are_told_apart() {
    let env = [("RCCL_MSCCL_ENABLE", "0"), ("RCCL_NOT_A_SETTING", "1"), ("NCCL_DEBUG", "INFO")];
    let got = rccl_only_settings(env.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    assert_eq!(got, ["RCCL_MSCCL_ENABLE"]);
    assert_eq!(RCCL_DEFAULTS, [("NCCL_CUMEM_ENABLE", "0")]);
}

#[test]
fn rccl_settings_with_an_nccl_equivalent_are_mapped() {
    let env = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    // RCCL marks no ranges by default; RCCL_LOG_ROCTX=1 is NCCL's NVTX ranges.
    assert_eq!(mapped(env(&[]).into_iter()), [("NCCL_NVTX_DISABLE", "1".to_string())]);
    let got = mapped(env(&[("RCCL_LOG_ROCTX", "1"), ("RCCL_LL128_FORCE_ENABLE", "1")]).into_iter());
    assert_eq!(got, [("NCCL_PROTO", "LL,LL128,Simple".to_string()), ("NCCL_NVTX_DISABLE", "0".to_string())]);
    // What the program gave NCCL stays; mapped settings are not reported as RCCL's alone.
    let given = env(&[("RCCL_LL128_FORCE_ENABLE", "1"), ("NCCL_PROTO", "Simple"), ("NCCL_NVTX_DISABLE", "0")]);
    assert!(mapped(given.clone().into_iter()).is_empty());
    assert!(rccl_only_settings(given.into_iter()).is_empty());
}

#[test]
fn bias_kernels_exist_for_rccls_architectures() {
    assert!(arch::bias_supported("gfx950:sramecc+:xnack-"));
    assert!(arch::bias_supported("gfx942"));
    assert!(!arch::bias_supported("gfx1250"));
    assert!(!arch::bias_supported("gfx90a:xnack-"));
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
