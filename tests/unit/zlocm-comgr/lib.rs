use super::*;

#[path = "../common/bundle.rs"]
mod fixture;
use fixture::{ccob_v3, plain};

#[test]
fn flags_read_as_rocclr_reads_them() {
    assert_eq!(atoi(" 12x"), 12);
    assert_eq!(atoi("-3"), -3);
    assert_eq!(atoi("true"), 0);
    // SAFETY: the test owns these variables.
    unsafe {
        std::env::set_var("ZLOCM_TEST_FLAG_A", "true");
        std::env::set_var("ZLOCM_TEST_FLAG_B", "0");
        std::env::set_var("ZLOCM_TEST_FLAG_C", "yes");
        std::env::set_var("ZLOCM_TEST_OPTS", "  -O1   -g ");
    }
    assert!(flag_bool("ZLOCM_TEST_FLAG_A", false));
    assert!(!flag_bool("ZLOCM_TEST_FLAG_B", true));
    assert!(!flag_bool("ZLOCM_TEST_FLAG_C", true));
    assert!(flag_bool("ZLOCM_TEST_FLAG_UNSET", true));
    let mut opts = vec!["-O3".to_string()];
    append_options("ZLOCM_TEST_OPTS", &mut opts);
    assert_eq!(opts, ["-O3", "-O1", "-g"]);
}

#[test]
fn runtime_unbundler_selects_hip_targets_in_plain_and_compressed_bundles() {
    let isa = "amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-";
    assert_eq!(link::unbundle_bitcode(b"BC\xc0\xde", isa).unwrap().as_ref(), b"BC\xc0\xde");
    let raw = plain(&[
        ("host-x86_64-unknown-linux-gnu-", b"host"),
        ("hipv4-amdgcn-amd-amdhsa--gfx950:sramecc-:xnack-", b"wrong feature"),
        ("hipv4-amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-", b"gfx950 device"),
        ("hip-amdgcn-amd-amdhsa--gfx1250", b"gfx1250 device"),
    ]);
    let compressed = ccob_v3(&raw);
    for bytes in [&raw, &compressed] {
        assert_eq!(link::unbundle_bitcode(bytes, isa).unwrap().as_ref(), b"gfx950 device");
        assert_eq!(link::unbundle_bitcode(bytes, "amdgcn-amd-amdhsa--gfx1250").unwrap().as_ref(), b"gfx1250 device");
        assert!(link::unbundle_bitcode(bytes, "amdgcn-amd-amdhsa--gfx942").is_err());
    }

    for id in ["hip-amdgcn-amd-amdhsa-gfx950", isa] {
        let legacy = plain(&[(id, b"legacy")]);
        assert_eq!(link::unbundle_bitcode(&legacy, isa).unwrap().as_ref(), b"legacy");
    }
}

#[test]
fn runtime_unbundler_accepts_both_spirv_environment_spellings() {
    let spirv = include_bytes!("../../data/spirv/link_second.spv");
    for id in ["hip-spirv64-amd-amdhsa-unknown-amdgcnspirv", "hip-spirv64-amd-amdhsa--amdgcnspirv"] {
        let packed = plain(&[("host-x86_64-unknown-linux-gnu-", b""), (id, spirv)]);
        assert_eq!(link::unbundle_spirv(&packed).unwrap(), spirv);
        assert_eq!(link::unbundle_spirv(&ccob_v3(&packed)).unwrap(), spirv);
    }
}
