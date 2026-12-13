use super::*;

#[test]
fn assembler_error_identifies_its_amd_instruction() {
    let code = include_bytes!("../../data/gfx950/basic.co");
    let name = "add_one";
    let kernel = zlocm_loader::kernel::kernel(code, name).unwrap();
    let image = zlocm_loader::kernel::image(code).unwrap();
    let profile = zlocm_isa::profile("gfx950").unwrap();
    let translated = zlocm_ptx::translate_with_locations(&kernel, &image, profile, 86).unwrap();
    let (at, line) = translated.ptx.lines().enumerate().find(|(_, l)| l.contains(" // AMD ")).unwrap();
    let location = line.rsplit_once(" // AMD ").unwrap().1;
    assert!(location.starts_with("0x"));

    let broken = translated.ptx.replacen(line, &format!("\tinvalid_opcode; // AMD {location}"), 1);
    let diagnostic = ptxas(&broken).unwrap().unwrap();
    assert_eq!(ptx_location(&diagnostic, &broken), Some((at + 1, location)), "{name}: {diagnostic}");
}
