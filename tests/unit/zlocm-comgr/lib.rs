use super::*;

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

/// A clang offload bundle of `entries` (id, contents).
fn bundle(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut header = BUNDLE_MAGIC.to_vec();
    header.extend((entries.len() as u64).to_le_bytes());
    let table: usize = entries.iter().map(|(id, _)| 24 + id.len()).sum();
    let mut offset = header.len() + table;
    let mut body = Vec::new();
    for (id, data) in entries {
        header.extend((offset as u64).to_le_bytes());
        header.extend((data.len() as u64).to_le_bytes());
        header.extend((id.len() as u64).to_le_bytes());
        header.extend(id.as_bytes());
        body.extend_from_slice(data);
        offset += data.len();
    }
    header.extend(body);
    header
}

#[test]
fn runtime_unbundler_matches_entries_as_clr() {
    let isa = "amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-";
    assert_eq!(link::unbundle_bitcode(b"BC\xc0\xde", isa), (0, 4));
    // clr compares an entry id stripped of "hip-amdgcn-amd-amdhsa-" (one dash) with a processor stripped of
    // "amdgcn-amd-amdhsa--" (two): clang's ids ("--gfx950") never match, and the result is empty.
    let b = bundle(&[("host-x86_64-unknown-linux-gnu-", b"host"), ("hip-amdgcn-amd-amdhsa--gfx950", b"device")]);
    assert!(check_if_bundled(&b));
    assert_eq!(link::unbundle_bitcode(&b, isa), (0, 0));
    // An id equal to the device's ISA matches outright.
    let b = bundle(&[("x", b"a"), (isa, b"device")]);
    let (o, n) = link::unbundle_bitcode(&b, isa);
    assert_eq!(&b[o..o + n], b"device");
}
