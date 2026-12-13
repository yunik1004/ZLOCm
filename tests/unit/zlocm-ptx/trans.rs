use super::*;

/// The string literals of the `asm(...)` statement in the body of C function `name` of `source`, joined.
fn asm_of(source: &str, name: &str) -> String {
    let at = source.find(&format!(" {name}(")).unwrap_or_else(|| panic!("{name} in amd_math.h"));
    let body = &source[at..];
    let body = &body[body.find("asm(").expect("an asm statement") + 4..];
    let mut text = String::new();
    let mut rest = body.trim_start();
    while let Some(lit) = rest.strip_prefix('"') {
        let end = lit.find('"').unwrap();
        text.push_str(&lit[..end]);
        rest = lit[end + 1..].trim_start();
    }
    text
}

/// The kernels' copy of the translations (crates/zlocm-kernels/cu/amd_math.h) is the templates', `$0` and `$d` its
/// operands 1 and 0, `%` doubled.
#[test]
fn amd_math_copy_is_the_translation() {
    let source = include_str!("../../../crates/zlocm-kernels/cu/amd_math.h");
    for name in [
        "v_log_f32",
        "v_exp_f32",
        "v_sin_f32",
        "v_cos_f32",
        "v_rcp_f32",
        "v_sqrt_f32",
        "v_rsq_f32",
        "v_rsq_f16",
        "v_rsq_f64",
        "v_rcp_f64",
    ] {
        let want = template(name).unwrap().replace('%', "%%").replace("$0", "%1").replace("$d", "%0");
        assert_eq!(asm_of(source, name), want, "{name}");
    }
}

#[test]
fn templates_cover_every_type() {
    for op in OPS {
        for ty in ["f16", "f32"] {
            assert!(template(&format!("v_{op}_{ty}")).is_some(), "{op} {ty}");
        }
    }
    for name in ["v_rcp_f64", "v_rsq_f64", "v_sqrt_f64", "v_rcp_iflag_f32"] {
        assert!(template(name).is_some(), "{name}");
    }
    assert!(template("v_exp_f64").is_none());
}
