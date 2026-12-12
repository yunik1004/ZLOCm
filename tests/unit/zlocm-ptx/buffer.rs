//! Unit tests of `zlocm-ptx/src/buffer.rs`, compiled as its `tests` module.

use super::*;

fn load(flags: u8) -> Inst {
    Inst {
        offset: 0,
        len: 8,
        format: Format::Mubuf,
        op: 0,
        name: "buffer_load_dword",
        dst: Operand::V(16),
        sdst: Operand::None,
        src: [Operand::V(1), Operand::S(24), Operand::S(7)],
        imm: 0,
        mods: zlocm_isa::gfx9::Mods { flags, ..Default::default() },
        dual: None,
    }
}

/// The range check follows idxen, not the stride (CDNA 4 ISA, 9.1.5.1): aiter's paged attention reads with
/// offen from resources of stride 4, relying on the offset check to read 0 past the buffer.
#[test]
fn range_checks_follow_idxen() {
    let (mut raw, mut structured) = (Em::new(2), Em::new(2));
    let r = resource(&mut raw, &load(1)).unwrap();
    let (_, _, ok) = locate(&mut raw, &load(1), &r, 0, 1, 4);
    let r = resource(&mut structured, &load(2)).unwrap();
    let (_, _, ok2) = locate(&mut structured, &load(2), &r, 0, 1, 4);
    // Raw (offen): the offset against num_records, unless add_tid makes it private.
    assert!(raw.body.contains(&format!("setp.le.u64 {}", ok[0])), "{}", raw.body);
    // Structured (idxen): the index alone.
    assert!(structured.body.contains(&format!("mov.pred {}", ok2[0])), "{}", structured.body);
    assert!(!structured.body.contains("setp.le.u64"), "{}", structured.body);
}

/// A raw buffer's range check counts soffset: Tensile's GEMMs load the rows past K of their last K tile at soffset
/// strides and need them read as 0 (rocSOLVER's SVD read uninitialized memory without it).
#[test]
fn raw_range_counts_soffset() {
    let mut em = Em::new(2);
    let r = resource(&mut em, &load(1)).unwrap();
    let (_, _, ok) = locate(&mut em, &load(1), &r, 0, 1, 4);
    // soffset widened, then added to the offset the check starts from.
    let wide = em.body.lines().find_map(|l| {
        l.trim().strip_prefix("cvt.u64.u32 ")?.strip_suffix(&format!(", {};", r.soffset)).map(str::to_string)
    });
    let wide = wide.unwrap_or_else(|| panic!("soffset is not widened:\n{}", em.body));
    assert!(em.body.lines().any(|l| l.trim().starts_with("add.u64") && l.contains(&wide)), "{}", em.body);
    assert!(em.body.contains(&format!("setp.le.u64 {}", ok[0])), "{}", em.body);
}
