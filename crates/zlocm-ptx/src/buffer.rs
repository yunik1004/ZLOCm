//! Buffer (MUBUF) loads, stores and atomics. A buffer access names a 128-bit resource in four SGPRs: a 48-bit base
//! address, a stride, the number of records and flags. Its address is `base + soffset + offset + stride * index`,
//! where the offset is the instruction's plus a VGPR's (offen) and the index a VGPR's (idxen) plus the lane's number
//! when the resource asks for it (add_tid). Accesses out of the buffer's range read 0 and write nothing, as the
//! CDNA ISA checks them: a structured buffer (idxen) past `num_records` records of index, a raw one (no idxen nor
//! add_tid, whatever its stride) past `num_records` bytes of soffset plus offset, a private one (add_tid without
//! idxen) never; each dword is checked on its own. The ISA's formula for raw buffers leaves soffset out, but the
//! hardware counts it: Tensile's GEMMs load the rows past K of their last K tile through soffset and need them read
//! as 0. A load with the LDS bit writes the LDS instead of registers, at `M0 + offset + lane * 4` (16 for 3 or 4
//! dwords), a byte or short extended to a dword. A swizzled resource interleaves records as the ISA's swizzled
//! addressing says; GFX9's has no element size field, taken as 4 bytes (the dword a swizzled access may cover at
//! most). With add_tid, a raw resource's DATA_FORMAT holds stride bits 17:14 and does not disable it. Typed (format)
//! accesses are in `memory::typed`.
//!
//! A gfx1250 resource holds a 57-bit base address, a 45-bit `num_records` from bit 57 and the stride at bits
//! 108-121, as its compiler builds them; ranges are checked as above.

use super::{Access, Ty, access, atomic, coherence, lds_destination, mem_access, src32, type_bytes};
use crate::{Em, Result, unsupported};
use zlocm_isa::gfx9::{Format, Inst, Operand};

/// What the instruction's resource says, read once.
pub(super) struct Resource {
    base: String,
    stride: String,
    records: String,
    add_tid: String,
    soffset: String,
    /// Whether it is swizzled, and its index stride's log2.
    swizzle: Option<(String, String)>,
}

pub(super) fn resource(em: &mut Em, i: &Inst) -> Result<Resource> {
    let Operand::S(r) = i.src[1] else { return unsupported("buffer resource") };
    let (base, stride, records, add_tid, hi, t) = (em.d(), em.t(), em.t(), em.p(), em.t(), em.t());
    let r = r as usize;
    if em.family == zlocm_isa::Family::Gfx12 {
        em.line(format!("and.b32 {hi}, %s{}, 0x1FFFFFF; mov.b64 {base}, {{%s{r}, {hi}}}", r + 1));
        // num_records past 32 bits: as many as 32 bits count.
        let (big, p) = (em.t(), em.p());
        em.line(format!(
            "shr.b32 {records}, %s{}, 25; shl.b32 {t}, %s{}, 7; or.b32 {records}, {records}, {t}",
            r + 1,
            r + 2
        ));
        em.line(format!("shr.b32 {big}, %s{}, 25; and.b32 {t}, %s{}, 0x3F; or.b32 {big}, {big}, {t}", r + 2, r + 3));
        em.line(format!("setp.ne.u32 {p}, {big}, 0; @{p} mov.b32 {records}, 0xFFFFFFFF"));
        em.line(format!("bfe.u32 {stride}, %s{}, 12, 14; setp.ne.u32 {add_tid}, 0, 0", r + 3));
        let soffset = src32(em, i.src[2], 0, Ty::U32)?;
        return Ok(Resource { base, stride, records, add_tid, soffset, swizzle: None });
    }
    em.line(format!("and.b32 {hi}, %s{}, 0xFFFF; mov.b64 {base}, {{%s{r}, {hi}}}", r + 1));
    em.line(format!("bfe.u32 {stride}, %s{}, 16, 14; mov.b32 {records}, %s{}", r + 1, r + 2));
    em.line(format!("and.b32 {t}, %s{}, 0x800000; setp.ne.u32 {add_tid}, {t}, 0", r + 3));
    // DATA_FORMAT 0 (invalid) disables the resource: every access is out of range. MIOpen's asm kernels switch
    // buffers off that way. A typed access takes its format from the instruction (MTBUF) or checks it itself; with
    // add_tid an untyped one has stride bits there.
    let typed = i.format == Format::Mtbuf || i.name.contains("_format");
    let (off, tid_stride) = (em.p(), em.p());
    em.line(format!("and.b32 {t}, %s{}, 0x78000; setp.eq.u32 {off}, {t}, 0", r + 3));
    if !typed {
        em.line(format!(
            "shr.b32 {t}, {t}, 1; @{add_tid} or.b32 {stride}, {stride}, {t}; mov.pred {tid_stride}, {add_tid}"
        ));
        em.line(format!("and.pred {off}, {off}, !{tid_stride}"));
    }
    if i.format != Format::Mtbuf {
        em.line(format!("@{off} mov.b32 {records}, 0"));
    }
    let (on, log) = (em.p(), em.t());
    em.line(format!(
        "and.b32 {t}, %s{}, 0x80000000; setp.ne.u32 {on}, {t}, 0; bfe.u32 {log}, %s{}, 21, 2",
        r + 1,
        r + 3
    ));
    em.line(format!("add.u32 {log}, {log}, 3"));
    let soffset = src32(em, i.src[2], 0, Ty::U32)?;
    Ok(Resource { base, stride, records, add_tid, soffset, swizzle: Some((on, log)) })
}

/// Half `h`'s address, and for each of `n` pieces of `size` bytes (4 apart) whether it is in range.
pub(super) fn locate(
    em: &mut Em,
    i: &Inst,
    res: &Resource,
    h: usize,
    n: usize,
    size: impl std::fmt::Display,
) -> (String, String, Vec<String>) {
    let (offen, idxen) = (i.mods.flags & 1 != 0, i.mods.flags & 2 != 0);
    let Operand::V(v) = i.src[0] else { unreachable!("buffer address operands are VGPRs") };
    let (off, idx, a, w) = (em.t(), em.t(), em.d(), em.d());
    em.line(format!("mov.u32 {off}, {}; mov.u32 {idx}, 0", i.imm));
    if idxen {
        let r = em.v(v, h);
        em.line(format!("mov.u32 {idx}, {r}"));
    }
    if offen {
        let r = em.v(if idxen { v + 1 } else { v }, h);
        em.line(format!("add.u32 {off}, {off}, {r}"));
    }
    let lane = em.t();
    em.line(format!("add.u32 {lane}, %lane, {}; @{} add.u32 {idx}, {idx}, {lane}", 32 * h, res.add_tid));
    em.line(format!("add.u32 {lane}, {off}, {}; cvt.u64.u32 {a}, {lane}; add.u64 {a}, {a}, {}", res.soffset, res.base));
    em.line(format!("mul.wide.u32 {w}, {idx}, {}; add.u64 {a}, {a}, {w}", res.stride));
    if let Some((on, log)) = &res.swizzle {
        // ((index / index_stride) * stride + offset / 4 * 4) * index_stride + index % index_stride * 4 + offset % 4.
        let (s, x, y) = (em.d(), em.d(), em.t());
        em.line(format!("shr.u32 {y}, {idx}, {log}; mul.wide.u32 {s}, {y}, {}", res.stride));
        em.line(format!(
            "and.b32 {y}, {off}, -4; cvt.u64.u32 {x}, {y}; add.u64 {s}, {s}, {x}; shl.b64 {s}, {s}, {log}"
        ));
        em.line(format!("shl.b32 {y}, 1, {log}; sub.u32 {y}, {y}, 1; and.b32 {y}, {y}, {idx}; shl.b32 {y}, {y}, 2"));
        em.line(format!("cvt.u64.u32 {x}, {y}; add.u64 {s}, {s}, {x}; and.b32 {y}, {off}, 3; cvt.u64.u32 {x}, {y}"));
        em.line(format!("add.u64 {s}, {s}, {x}; cvt.u64.u32 {x}, {}; add.u64 {s}, {s}, {x}", res.soffset));
        em.line(format!("@{on} add.u64 {a}, {}, {s}", res.base));
    }
    // The range checks of the module's comment: by index, not at all, or by soffset plus offset.
    let (by_index, end, records, start) = (em.p(), em.d(), em.d(), em.d());
    em.line(format!("setp.lt.u32 {by_index}, {idx}, {}", res.records));
    em.line(format!("cvt.u64.u32 {records}, {}", res.records));
    em.line(format!("cvt.u64.u32 {start}, {off}; cvt.u64.u32 {end}, {}; add.u64 {start}, {start}, {end}", res.soffset));
    let ok = (0..n)
        .map(|c| {
            let p = em.p();
            if idxen {
                em.line(format!("mov.pred {p}, {by_index}"));
            } else {
                em.line(format!("add.u64 {end}, {start}, {}; add.u64 {end}, {end}, {size}", 4 * c as u32));
                em.line(format!("setp.le.u64 {p}, {end}, {records}; or.pred {p}, {p}, {}", res.add_tid));
            }
            p
        })
        .collect();
    (a, off, ok)
}

pub(super) fn buffer(em: &mut Em, i: &Inst) -> Result<()> {
    if i.format == Format::Mtbuf || i.name.contains("_format") {
        return super::memory::typed(em, i);
    }
    if !matches!(i.src[0], Operand::V(_)) {
        return unsupported("buffer address");
    }
    let space = coherence(i, i.name.contains("load")).map_or(".global".to_string(), |o| format!("{o}.global"));
    let res = resource(em, i)?;
    if i.name.contains("_atomic_") {
        // The data (and the result) register is the instruction's vdata.
        let mut a = i.clone();
        a.src[1] = i.dst;
        let wide = i.name.ends_with("_x2") || i.name.ends_with("f64");
        return atomic(em, &a, ".global", &mut |em: &mut Em, h| {
            let (addr, _, ok) = locate(em, i, &res, h, 1, if wide { 8 } else { 4 });
            Ok((addr, Some(ok[0].clone())))
        });
    }
    let Some(acc) = access(i.name) else { return unsupported("buffer instruction") };
    let Operand::V(d) = i.dst else { return unsupported("buffer data register") };
    let size = type_bytes(acc.ty) as u32;
    let lds = i.mods.flags & 8 != 0;
    if lds && (acc.d16.is_some() || !acc.load) {
        return unsupported("buffer load to LDS");
    }
    for h in 0..em.halves {
        let (a, _, ok) = locate(em, i, &res, h, acc.n, size);
        let e = em.exec(h);
        let lds_at = lds.then(|| lds_destination(em, i.imm & 0xFFF, acc.n, h));
        for (c, ok) in ok.iter().enumerate() {
            let (go, out) = (em.p(), em.p());
            em.line(format!("and.pred {go}, {e}, {ok}; and.pred {out}, {e}, !{ok}"));
            piece(em, acc, &space, &a, c, d, h, &go, &out, lds_at.as_deref())?;
        }
    }
    Ok(())
}

/// Piece `c` of half `h`'s access at `a`: made where `go`, zero read where `out` (out of range).
#[allow(clippy::too_many_arguments)]
fn piece(
    em: &mut Em,
    acc: Access,
    space: &str,
    a: &str,
    c: usize,
    d: u16,
    h: usize,
    go: &str,
    out: &str,
    lds: Option<&str>,
) -> Result<()> {
    let off = 4 * c as i32;
    if !acc.load {
        let r = em.v(d + c as u16, h);
        match acc.d16 {
            Some(true) => {
                let t = em.t();
                em.line(format!("shr.u32 {t}, {r}, 16"));
                mem_access(em, go, space, a, 0, &t, acc.ty, false);
            }
            _ => mem_access(em, go, space, a, off, &r, acc.ty, false),
        }
        return Ok(());
    }
    if let Some(l) = lds {
        let t = em.t();
        em.line(format!("mov.b32 {t}, 0"));
        mem_access(em, go, space, a, off, &t, acc.ty, true);
        // Past the workgroup's LDS (`%ldsend`) the write is dropped, as on AMD.
        let (end, inside, w) = (em.t(), em.p(), em.p());
        em.line(format!("add.u32 {end}, {l}, {}; setp.le.u32 {inside}, {end}, %ldsend", off + 4));
        em.line(format!("or.pred {w}, {go}, {out}; and.pred {w}, {w}, {inside}"));
        let (sp, l) = em.lds_at(l);
        em.line(format!("@{w} st{sp}.b32 [{l}+{off}], {t}"));
        return Ok(());
    }
    let r = em.v(d + c as u16, h);
    match acc.d16 {
        None => {
            mem_access(em, go, space, a, off, &r, acc.ty, true);
            em.line(format!("@{out} mov.b32 {r}, 0"));
        }
        Some(hi) => {
            let t = em.t();
            em.line(format!("mov.b32 {t}, 0"));
            mem_access(em, go, space, a, 0, &t, acc.ty, true);
            em.line(format!(
                "@{go} bfi.b32 {r}, {t}, {r}, {}, 16; @{out} bfi.b32 {r}, 0, {r}, {}, 16",
                16 * hi as u32,
                16 * hi as u32
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/buffer.rs"]
mod tests;
