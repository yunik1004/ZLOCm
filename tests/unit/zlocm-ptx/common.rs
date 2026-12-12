//! What the unit tests of `zlocm-ptx`'s modules share: `crate::tests::common`.

use zlocm_isa::gfx9::{Format, Inst, Operand};

/// An 8-byte `format` instruction `name` at offset 0 writing `dst` from `src`, without immediate or modifiers.
pub(crate) fn inst(format: Format, name: &'static str, dst: Operand, src: [Operand; 3]) -> Inst {
    Inst {
        offset: 0,
        len: 8,
        format,
        op: 0,
        name,
        dst,
        sdst: Operand::None,
        src,
        imm: 0,
        mods: Default::default(),
        dual: None,
    }
}
