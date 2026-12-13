use super::*;
use std::path::PathBuf;

#[path = "../common/elf.rs"]
mod elf;
#[path = "../common/offload.rs"]
mod offload;

struct Temp(PathBuf);

impl Temp {
    fn new(case: &str) -> Self {
        let path = std::env::temp_dir().join(format!("zlocm-tools-{}-{case}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reads_regular_nested_and_thin_archives() {
    let dir = Temp::new("archives");
    fs::create_dir(dir.0.join("members")).unwrap();
    let gfx950 = include_bytes!("../../data/gfx950/basic.co");
    let gfx1250 = include_bytes!("../../data/gfx1250/basic.co");
    let first = "members/device-object-for-gfx950.co";
    let second = "members/device-object-for-gfx1250.co";
    fs::write(dir.0.join(first), gfx950).unwrap();
    fs::write(dir.0.join(second), gfx1250).unwrap();

    let ar = |args: &[&str]| {
        let result = std::process::Command::new("ar").args(args).current_dir(&dir.0).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    };
    ar(&["crs", "regular.a", first, second]);
    ar(&["crs", "nested.a", "regular.a"]);
    ar(&["crsT", "thin.a", first, second]);
    ar(&["crsT", "thin-from-regular.a", "regular.a"]);
    let packaged = offload::pack(3, &[(1, gfx1250)]);
    let host = elf::host_elf(&[(".llvm.offloading", object::elf::SHT_PROGBITS, &packaged)]);
    let host_path = dir.0.join("host.o");
    fs::write(&host_path, host).unwrap();
    // Without a symbol table, the first member begins at byte 68, off the ELF64 alignment.
    ar(&["crS", "unaligned.a", "host.o"]);
    let wrapped = input::read_objects(&dir.0.join("unaligned.a"), None).unwrap();
    assert_eq!(wrapped.len(), 1);
    assert_eq!(wrapped[0].data, gfx1250);
    ar(&["crsT", "thin-host.a", host_path.to_str().unwrap(), first]);
    let wrapped = input::read_objects(&dir.0.join("thin-host.a"), None).unwrap();
    assert_eq!(wrapped.len(), 2);
    assert_eq!(wrapped[0].data, gfx1250);
    assert_eq!(wrapped[1].data, gfx950);

    for name in ["regular.a", "nested.a", "thin.a", "thin-from-regular.a"] {
        let path = dir.0.join(name);
        let all = input::read_objects(&path, None).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].data, gfx950);
        assert_eq!(all[1].data, gfx1250);
        let selected = input::read_objects(&path, Some(0x49)).unwrap();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].data, gfx1250);
    }
    fs::remove_file(dir.0.join(first)).unwrap();
    let error = input::read_objects(&dir.0.join("thin.a"), None).unwrap_err();
    assert!(error.contains("thin.a") && error.contains(first), "{error}");
    assert_eq!(input::read_objects(&dir.0.join("regular.a"), None).unwrap().len(), 2);
    assert_eq!(input::read_objects(&dir.0.join("thin-from-regular.a"), None).unwrap().len(), 2);
}

#[test]
fn extraction_indexes_saved_objects_and_reports_failed_writes() {
    let dir = Temp::new("extract");
    let list = dir.0.join("list.txt");
    let out = dir.0.join("output");
    let first = dir.0.join("gfx950.co");
    let second = dir.0.join("gfx1250.co");
    let gfx950 = include_bytes!("../../data/gfx950/basic.co");
    fs::write(&first, gfx950).unwrap();
    fs::write(&second, include_bytes!("../../data/gfx1250/basic.co")).unwrap();
    fs::write(&list, format!("{}\n{}\n{}\n", first.display(), second.display(), first.display())).unwrap();
    fs::create_dir(&out).unwrap();
    let blocked = out.join("gfx950");
    fs::write(&blocked, b"existing file").unwrap();

    assert!(extract::extract(&out, &list).unwrap_err().to_string().contains("failed to save 2 code objects"));
    let index = fs::read_to_string(out.join("index.tsv")).unwrap();
    assert_eq!(index.lines().count(), 1);
    assert!(index.contains("\tgfx1250\t"));
    assert_eq!(fs::read(&blocked).unwrap(), b"existing file");
    assert_eq!(fs::read_to_string(out.join("machs.tsv")).unwrap(), "0x49\t1\n0x4f\t2\n");

    fs::remove_file(&blocked).unwrap();
    extract::extract(&out, &list).unwrap();
    let index = fs::read_to_string(out.join("index.tsv")).unwrap();
    assert_eq!(index.lines().count(), 3);
    assert_eq!(index.matches("\tgfx950\t").count(), 2);
    let mut outputs = fs::read_dir(&blocked).unwrap();
    let saved = outputs.next().unwrap().unwrap().path();
    assert!(outputs.next().is_none());
    assert_eq!(fs::read(&saved).unwrap(), gfx950);

    fs::write(&saved, b"incomplete").unwrap();
    assert!(extract::extract(&out, &list).unwrap_err().to_string().contains("failed to save 2 code objects"));
    assert_eq!(fs::read_to_string(out.join("index.tsv")).unwrap().lines().count(), 1);
    assert_eq!(fs::read(&saved).unwrap(), b"incomplete");
}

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
