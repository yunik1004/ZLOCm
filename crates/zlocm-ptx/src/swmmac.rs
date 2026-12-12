//! GFX12's sparse WMMAs (`v_swmmac_*_16x16x32_*` and `v_swmmac_i32_16x16x64_iu4`, RDNA 4 ISA 7.12.3), made dense:
//! their A expanded into the layout of the dense WMMA of the same depth (`mfma::wmma_input`), which `mfma::wmma`
//! then computes. B is already in that layout.
//!
//! The layouts are those of AMD's matrix instruction calculator for RDNA 4 in wave32. In each lane, the packed A of
//! row lane % 16 holds the two kept values of its l-th group of four k at bits 2 b l and 2 b l + b (b the element
//! size: whole registers for 16 bits), with the two-bit places of that group at bits 4 l and 4 l + 2 of the index
//! register; the dense layout has the group's four k as elements 4 l to 4 l + 3 of the same lane. Both layouts put
//! group l of the lanes 16-31 after the lanes 0-15's along k alike, so no value moves between lanes.

use crate::{Em, Result, unsupported};
use zlocm_isa::gfx9::{Inst, Operand};

/// The dense WMMAs of GFX12's sparse ones (`v_swmmac_` with `v_wmma_` for it). `v_wmma_i32_16x16x32_iu8`,
/// `v_wmma_f32_16x16x32_{fp8,bf8}_{fp8,bf8}` and `v_wmma_i32_16x16x64_iu4` are no instructions, but `mfma::wmma`
/// makes them as their names say.
pub(crate) const DENSE: [&str; 11] = [
    "v_wmma_f32_16x16x32_f16",
    "v_wmma_f32_16x16x32_bf16",
    "v_wmma_f16_16x16x32_f16",
    "v_wmma_bf16_16x16x32_bf16",
    "v_wmma_i32_16x16x32_iu8",
    "v_wmma_i32_16x16x32_iu4",
    "v_wmma_i32_16x16x64_iu4",
    "v_wmma_f32_16x16x32_fp8_fp8",
    "v_wmma_f32_16x16x32_fp8_bf8",
    "v_wmma_f32_16x16x32_bf8_fp8",
    "v_wmma_f32_16x16x32_bf8_bf8",
];

/// This lane's registers of the dense A of the GFX12 sparse WMMA `i`. Its index register holds two sets of 16 bits
/// (OPSEL[0], INDEX_KEY, picks one), but for `v_swmmac_i32_16x16x64_iu4`'s one of 32. A group's first value goes to
/// the place its first index names unless that is 3, the second to its second's unless that is 0, the first
/// winning a place both name (the ISA's expansion).
pub(crate) fn operands(em: &mut Em, i: &Inst) -> Result<Vec<String>> {
    let bits: u32 = if i.name.contains("f16") {
        16
    } else if i.name.contains("iu4") {
        4
    } else {
        8
    };
    let groups: u32 = if i.name.ends_with("16x16x64_iu4") { 8 } else { 4 };
    // NEG_LO and NEG_HI of a 16-bit A negate the low and high halves of its packed registers ("applied on SRC0's low
    // 16bit"): the group's first and second values.
    let neg = |half: u8| bits == 16 && half & 1 != 0;
    let (neg0, neg1) = (neg(i.mods.neg), neg(i.mods.neg_hi));
    if i.mods.op_sel & 2 != 0 || (groups == 8 && i.mods.op_sel & 1 != 0) {
        return unsupported("sparse WMMA");
    }
    let (a, Operand::V(x)) = (i.src[0], i.src[2]) else { return unsupported("sparse WMMA operands") };
    let (index, r) = (em.t(), em.v(x, 0));
    em.line(format!("shr.u32 {index}, {r}, {}", 16 * (i.mods.op_sel & 1) as u32));
    let dense: Vec<String> = (0..(4 * groups * bits).div_ceil(32)).map(|_| em.t()).collect();
    for d in &dense {
        em.line(format!("mov.b32 {d}, 0"));
    }
    let (v0, v1, i0, i1, val, p, q) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.p(), em.p());
    for l in 0..groups {
        let at = 2 * bits * l;
        let reg = super::mfma::matrix_reg(em, a, (at / 32) as u16)?;
        em.line(format!("bfe.u32 {v0}, {reg}, {}, {bits}; bfe.u32 {v1}, {reg}, {}, {bits}", at % 32, at % 32 + bits));
        for (v, on) in [(&v0, neg0), (&v1, neg1)] {
            if on {
                em.line(format!("xor.b32 {v}, {v}, 0x8000"));
            }
        }
        em.line(format!("bfe.u32 {i0}, {index}, {}, 2; bfe.u32 {i1}, {index}, {}, 2", 4 * l, 4 * l + 2));
        for t in 0..4u32 {
            em.line(format!("mov.b32 {val}, 0"));
            if t > 0 {
                em.line(format!("setp.eq.u32 {q}, {i1}, {t}; @{q} mov.b32 {val}, {v1}"));
            }
            if t < 3 {
                em.line(format!("setp.eq.u32 {p}, {i0}, {t}; @{p} mov.b32 {val}, {v0}"));
            }
            let bit = (4 * l + t) * bits;
            let d = &dense[(bit / 32) as usize];
            em.line(format!("shl.b32 {val}, {val}, {}; or.b32 {d}, {d}, {val}", bit % 32));
        }
    }
    Ok(dense)
}
