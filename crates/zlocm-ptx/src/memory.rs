//! Memory instructions beyond the plain loads, stores and atomics of `gfx9.rs` and `buffer.rs`: read-modify-writes
//! PTX has no atomic for (compare-and-swap loops), the remaining LDS instructions (exchanges of two, conditional
//! exchanges, the forward permute, LDS barrier arrivals), transposing reads of 6-bit elements and from global memory,
//! typed (format) buffer accesses, and gfx1250's monitored, block, add-tid and cluster loads.

use super::buffer::{Resource, locate, resource};
use super::{
    Ty, address, async_lds, coherence, flat, lds_address, lds_destination, mem_access, put_vector, src, src32,
};
use crate::{Em, Result, unsupported};
use std::fmt::Write;
use zlocm_isa::Family;
use zlocm_isa::gfx9::{EXEC, Format, Inst, M0, Operand};

/// A read-modify-write without a PTX atomic, as the ISA defines it (`tmp` the old value, `a` DATA, `b` DATA2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Rmw {
    /// `a - tmp`.
    Rsub,
    /// `(tmp & ~a) | b`.
    Mskor,
    /// `tmp == a ? b : tmp`, compared as floats.
    Cmpst,
    /// Float minimum and maximum: the number of a number and a NaN.
    Min,
    Max,
    /// 64-bit `tmp >= a ? 0 : tmp + 1` and `tmp == 0 || tmp > a ? a : tmp - 1`.
    Inc,
    Dec,
    /// `tmp >= a ? tmp - a : tmp`, and `tmp >= a ? tmp - a : 0`.
    CondSub,
    SubClamp,
    /// `tmp >= a ? tmp - a : tmp + b`.
    Wrap,
    /// An LDS barrier's arrival (`a` arrivals): see `next`.
    Arrive,
    /// Packed bf16 addition.
    PkAddBf16,
}

/// The read-modify-write of the atomic `op` (a DS name past `ds_` without `_rtn`, or a FLAT/buffer one past
/// `_atomic_` without `_x2`, `wide` telling that suffix), whether it is 64-bit, and whether it is a float one.
pub(super) fn rmw(op: &str, wide: bool) -> Option<(Rmw, bool, bool)> {
    use Rmw::*;
    Some(match op {
        "rsub_u32" => (Rsub, false, false),
        "rsub_u64" => (Rsub, true, false),
        "mskor_b32" => (Mskor, false, false),
        "mskor_b64" => (Mskor, true, false),
        "cmpst_f32" => (Cmpst, false, true),
        "cmpst_f64" => (Cmpst, true, true),
        "min_f32" | "min_num_f32" => (Min, false, true),
        "max_f32" | "max_num_f32" => (Max, false, true),
        "min_f64" => (Min, true, true),
        "max_f64" => (Max, true, true),
        "inc_u64" => (Inc, true, false),
        "dec_u64" => (Dec, true, false),
        "inc" if wide => (Inc, true, false),
        "dec" if wide => (Dec, true, false),
        "cond_sub_u32" => (CondSub, false, false),
        "sub_clamp_u32" => (SubClamp, false, false),
        "wrap_b32" => (Wrap, false, false),
        "atomic_barrier_arrive_b64" | "atomic_async_barrier_arrive_b64" => (Arrive, true, false),
        "pk_add_bf16" => (PkAddBf16, false, false),
        _ => return None,
    })
}

/// The value `op` stores, from the old value `tmp` and the data `a`, `b`. Float minimum and maximum are IEEE's
/// minimumNumber / maximumNumber on GFX12 (`*_num_*`, -0 below +0); GFX9's `src < tmp ? src : tmp` keeps `tmp` of two
/// zeros. An LDS barrier (LLVM's `ds_barrier_state`: pending count in bits 27:0, phase in 31:28, init count in
/// 63:32) loses `a` pending arrivals; when that would take the count below zero it is reloaded with the init count
/// and the phase decremented (modulo 16), as MLIR's AMDGPU dialect describes it.
fn next(em: &mut Em, op: Rmw, wide: bool, tmp: &str, a: &str, b: &str) -> String {
    let (w, n, p, q) = (if wide { 64 } else { 32 }, em.temp(wide), em.p(), em.p());
    let f = if wide { "f64" } else { "f32" };
    match op {
        Rmw::Rsub => em.line(format!("sub.u{w} {n}, {a}, {tmp}")),
        Rmw::Mskor => em.line(format!("not.b{w} {n}, {a}; and.b{w} {n}, {n}, {tmp}; or.b{w} {n}, {n}, {b}")),
        Rmw::Cmpst => em.line(format!("setp.eq.{f} {p}, {tmp}, {a}; selp.b{w} {n}, {b}, {tmp}, {p}")),
        Rmw::Min | Rmw::Max => {
            let (m, bits) = if op == Rmw::Min { ("min", "or") } else { ("max", "and") };
            em.line(format!("{m}.{f} {n}, {tmp}, {a}"));
            if em.family == Family::Gfx12 {
                // Equal values: the same bits but for the sign of zeros, which min ORs and max ANDs.
                em.line(format!("setp.eq.{f} {p}, {tmp}, {a}; @{p} {bits}.b{w} {n}, {tmp}, {a}"));
            } else {
                em.line(format!("setp.eq.{f} {p}, {tmp}, {a}; @{p} mov.b{w} {n}, {tmp}"));
            }
        }
        Rmw::Inc => em.line(format!("setp.ge.u64 {p}, {tmp}, {a}; add.u64 {n}, {tmp}, 1; @{p} mov.b64 {n}, 0")),
        Rmw::Dec => {
            em.line(format!("setp.eq.u64 {p}, {tmp}, 0; setp.gt.u64 {q}, {tmp}, {a}; or.pred {p}, {p}, {q}"));
            em.line(format!("sub.u64 {n}, {tmp}, 1; @{p} mov.b64 {n}, {a}"));
        }
        Rmw::CondSub | Rmw::SubClamp => {
            let low = if op == Rmw::CondSub { tmp } else { "0" };
            em.line(format!("setp.ge.u32 {p}, {tmp}, {a}; sub.u32 {n}, {tmp}, {a}; @!{p} mov.b32 {n}, {low}"));
        }
        Rmw::Wrap => {
            let t = em.t();
            em.line(format!("setp.ge.u32 {p}, {tmp}, {a}; sub.u32 {n}, {tmp}, {a}; add.u32 {t}, {tmp}, {b}"));
            em.line(format!("@!{p} mov.b32 {n}, {t}"));
        }
        Rmw::Arrive => {
            let (pending, count, top, x) = (em.d(), em.d(), em.d(), em.d());
            em.line(format!("and.b64 {pending}, {tmp}, 0xFFFFFFF; and.b64 {count}, {a}, 0xFFFFFFFF"));
            em.line(format!("setp.ge.u64 {p}, {pending}, {count}; sub.u64 {n}, {tmp}, {count}"));
            // The reload: init count, phase - 1.
            em.line(format!("shr.u64 {top}, {tmp}, 28; add.u64 {top}, {top}, 15; and.b64 {top}, {top}, 15"));
            em.line(format!("shl.b64 {top}, {top}, 28; shr.u64 {x}, {tmp}, 32; and.b64 {x}, {x}, 0xFFFFFFF"));
            em.line(format!(
                "or.b64 {top}, {top}, {x}; and.b64 {x}, {tmp}, 0xFFFFFFFF00000000; or.b64 {top}, {top}, {x}"
            ));
            em.line(format!("@!{p} mov.b64 {n}, {top}"));
        }
        Rmw::PkAddBf16 => {
            // fma.rn.bf16x2 (sm_80) rounds once: tmp * 1 + a.
            let one = em.t();
            em.line(format!("mov.b32 {one}, 0x3F803F80; fma.rn.bf16x2 {n}, {tmp}, {one}, {a}"));
        }
    }
    n
}

/// An LDS barrier arrive of 1 (`DS_ATOMIC_ASYNC_BARRIER_ARRIVE_B64`) at the LDS byte address `at` (with
/// `%ldsbase`) where `exec`, labelled `label`.
pub(super) fn arrive(em: &mut Em, label: &str, exec: &str, at: &str) {
    let (sp, at) = em.lds_at(at);
    cas_loop(em, label, exec, sp, &at, Rmw::Arrive, true, ["1", "0"]);
}

/// A compare-and-swap loop making `op` at `[at]` in `space` where `exec`, labelled `label`: the old value.
#[allow(clippy::too_many_arguments)]
fn cas_loop(em: &mut Em, label: &str, exec: &str, space: &str, at: &str, op: Rmw, wide: bool, ab: [&str; 2]) -> String {
    let w = if wide { 64 } else { 32 };
    let (old, got, p) = (em.temp(wide), em.temp(wide), em.p());
    em.line(format!("mov.b{w} {old}, 0; @!{exec} bra {label}D; ld.volatile{space}.b{w} {old}, [{at}]"));
    let _ = writeln!(em.body, "{label}T:");
    let new = next(em, op, wide, &old, ab[0], ab[1]);
    em.line(format!("atom{space}.cas.b{w} {got}, [{at}], {old}, {new}"));
    em.line(format!("setp.ne.b{w} {p}, {got}, {old}; mov.b{w} {old}, {got}; @{p} bra {label}T"));
    let _ = writeln!(em.body, "{label}D:");
    old
}

/// A FLAT, GLOBAL or buffer atomic `op` (see `rmw`), the data in `src[1]` (and the next register or pair for two
/// data), the old value to the destination with glc.
pub(super) fn atomic(
    em: &mut Em,
    i: &Inst,
    space: &str,
    at: &mut super::AtomicAddress,
    op: Rmw,
    wide: bool,
) -> Result<()> {
    let Operand::V(data) = i.src[1] else { return unsupported("atomic data") };
    let ty = if wide { Ty::B64 } else { Ty::B32 };
    for h in 0..em.halves {
        let (a, made) = at(em, h)?;
        let mut e = em.exec(h);
        if let Some(m) = made {
            let p = em.p();
            em.line(format!("and.pred {p}, {e}, {m}"));
            e = p;
        }
        let v = src(em, Operand::V(data), h, ty)?;
        let old = cas_loop(em, &format!("RM{}_{h}", i.offset), &e, space, &a, op, wide, [&v, ""]);
        if i.mods.cache & 1 == 1 {
            put_vector(em, i.dst, h, &old, ty, &e)?;
        }
    }
    Ok(())
}

/// The LDS instructions `gfx9::ds` leaves here; false for others.
pub(super) fn ds(em: &mut Em, i: &Inst, addr: u16) -> Result<bool> {
    let n = i.name;
    match n {
        "ds_permute_b32" => forward_permute(em, i)?,
        "ds_wrxchg2_rtn_b32" | "ds_wrxchg2st64_rtn_b32" | "ds_wrxchg2_rtn_b64" | "ds_wrxchg2st64_rtn_b64" => {
            exchange2(em, i, addr)?
        }
        "ds_condxchg32_rtn_b64" => condxchg32(em, i, addr)?,
        "ds_read_b96_tr_b6" | "ds_load_tr6_b96" => transpose(em, i, 6, 96, false)?,
        "ds_pk_add_f16" | "ds_pk_add_rtn_f16" => ds_rmw(em, i, addr, None, false)?,
        _ => match n.strip_prefix("ds_").and_then(|o| rmw(&o.replace("_rtn", ""), false)) {
            Some((op, wide, _)) => ds_rmw(em, i, addr, Some(op), wide)?,
            None => return Ok(false),
        },
    }
    Ok(true)
}

/// An LDS read-modify-write (`op` None: packed f16 addition, PTX's own atomic). Past the workgroup's LDS nothing is
/// written and 0 returned, as for the other LDS atomics. The asynchronous barrier arrival counts one arrival per
/// lane; its asynchronous loads are made when they run, so it arrives at once.
fn ds_rmw(em: &mut Em, i: &Inst, addr: u16, op: Option<Rmw>, wide: bool) -> Result<()> {
    let ty = if wide { Ty::B64 } else { Ty::B32 };
    let two = matches!(op, Some(Rmw::Mskor | Rmw::Cmpst | Rmw::Wrap));
    let async_arrive = i.name == "ds_atomic_async_barrier_arrive_b64";
    for h in 0..em.halves {
        let (a, e) = (lds_address(em, addr, h), em.exec(h));
        let v = if async_arrive {
            let one = em.d();
            em.line(format!("mov.b64 {one}, 1"));
            one
        } else {
            src(em, i.src[1], h, ty)?
        };
        let b = if two { src(em, i.src[2], h, ty)? } else { String::new() };
        let (end, inside) = (em.t(), em.p());
        em.line(format!(
            "add.u32 {end}, {a}, {}; setp.le.u32 {inside}, {end}, %ldsend; and.pred {inside}, {inside}, {e}",
            i.imm as u32 + if wide { 8 } else { 4 }
        ));
        let (space, la) = em.lds_at(&a);
        let at = format!("{la}+{}", i.imm);
        let old = match op {
            Some(op) => cas_loop(em, &format!("RM{}_{h}", i.offset), &inside, space, &at, op, wide, [&v, &b]),
            None => {
                let old = em.t();
                em.line(format!("mov.b32 {old}, 0; @{inside} atom{space}.add.noftz.f16x2 {old}, [{at}], {v}"));
                old
            }
        };
        if i.name.contains("_rtn_") {
            put_vector(em, i.dst, h, &old, ty, &e)?;
        }
    }
    Ok(())
}

/// `ds_wrxchg2[st64]_rtn_b32/b64`: two exchanges, of data0 at offset0 and data1 at offset1 (in elements, of 64
/// with st64), the old values returned one after the other.
fn exchange2(em: &mut Em, i: &Inst, addr: u16) -> Result<()> {
    let wide = i.name.ends_with("b64");
    let (ty, bytes) = if wide { (Ty::B64, 8) } else { (Ty::B32, 4) };
    let unit = bytes * if i.name.contains("st64") { 64 } else { 1 };
    let Operand::V(d) = i.dst else { return unsupported("LDS exchange destination") };
    for h in 0..em.halves {
        let (a, e) = (lds_address(em, addr, h), em.exec(h));
        for j in 0..2 {
            let off = unit * ((i.imm as u32 >> (8 * j)) & 0xff);
            let v = src(em, i.src[1 + j], h, ty)?;
            let (end, inside, old) = (em.t(), em.p(), em.temp(wide));
            em.line(format!(
                "add.u32 {end}, {a}, {}; setp.le.u32 {inside}, {end}, %ldsend; and.pred {inside}, {inside}, {e}",
                off + bytes
            ));
            let (space, la) = em.lds_at(&a);
            em.line(format!("mov.b{} {old}, 0; @{inside} atom{space}.exch.b{0} {old}, [{la}+{off}], {v}", 8 * bytes));
            put_vector(em, Operand::V(d + (j * bytes as usize / 4) as u16), h, &old, ty, &e)?;
        }
    }
    Ok(())
}

/// `ds_condxchg32_rtn_b64`: at `(addr + offset) & 0xfff8` and 4 past it, each dword of the data whose bit 31 is set
/// is written with that bit cleared; the old dwords are returned.
fn condxchg32(em: &mut Em, i: &Inst, addr: u16) -> Result<()> {
    let (Operand::V(d), Operand::V(data)) = (i.dst, i.src[1]) else { return unsupported("ds_condxchg32 operands") };
    for h in 0..em.halves {
        let (a, av, e) = (em.t(), em.v(addr, h), em.exec(h));
        em.line(format!("add.u32 {a}, {av}, {}; and.b32 {a}, {a}, 0xFFF8; add.u32 {a}, {a}, %ldsbase", i.imm));
        for j in 0..2u16 {
            let (v, end, inside, set, new, old) = (em.v(data + j, h), em.t(), em.p(), em.p(), em.t(), em.t());
            em.line(format!(
                "add.u32 {end}, {a}, {}; setp.le.u32 {inside}, {end}, %ldsend; and.pred {inside}, {inside}, {e}",
                4 * j + 4
            ));
            em.line(format!("setp.lt.s32 {set}, {v}, 0; and.b32 {new}, {v}, 0x7FFFFFFF; mov.b32 {old}, 0"));
            let (space, la) = em.lds_at(&a);
            em.line(format!("and.pred {set}, {set}, {inside}; and.pred {inside}, {inside}, !{set}"));
            em.line(format!("@{set} atom{space}.exch.b32 {old}, [{la}+{}], {new}", 4 * j));
            em.line(format!("@{inside} ld.volatile{space}.b32 {old}, [{la}+{}]", 4 * j));
            put_vector(em, Operand::V(d + j), h, &old, Ty::B32, &e)?;
        }
    }
    Ok(())
}

/// The value half `h` of the source lane `lane` (0 to 32 x halves - 1) holds in `vals` (one per half).
fn from_lane(em: &mut Em, vals: &[String], lane: &str) -> String {
    let (idx, v) = (em.t(), em.t());
    em.line(format!("and.b32 {idx}, {lane}, 31; shfl.sync.idx.b32 {v}, {}, {idx}, 31, -1", vals[0]));
    if let [_, high] = vals {
        let (b, hi) = (em.t(), em.p());
        em.line(format!("setp.ge.u32 {hi}, {lane}, 32; shfl.sync.idx.b32 {b}, {high}, {idx}, 31, -1"));
        em.line(format!("selp.b32 {v}, {b}, {v}, {hi}"));
    }
    v
}

/// `ds_permute_b32`: each active lane sends data0 to lane `(addr + offset) / 4` of the wave; of several sending to
/// one lane the highest wins, and a lane none sends to gets 0 (the ISA's pseudo-code). Each lane looks at every
/// lane in turn.
fn forward_permute(em: &mut Em, i: &Inst) -> Result<()> {
    let (Operand::V(addr), Operand::V(data)) = (i.src[0], i.src[1]) else { return unsupported("permute operands") };
    let lanes = 32 * em.halves;
    let (mut to, mut vals, mut act, mut out) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for h in 0..em.halves {
        let (t, a, av, e) = (em.t(), em.t(), em.v(addr, h), em.exec(h));
        em.line(format!("add.u32 {t}, {av}, {}; shr.u32 {t}, {t}, 2; and.b32 {t}, {t}, {}", i.imm, lanes - 1));
        em.line(format!("selp.b32 {a}, 1, 0, {e}"));
        let r = em.t();
        em.line(format!("mov.b32 {r}, 0"));
        to.push(t);
        act.push(a);
        vals.push(em.v(data, h));
        out.push(r);
    }
    let k = em.t();
    let label = format!("FP{}", i.offset);
    em.line(format!("mov.u32 {k}, 0"));
    let _ = writeln!(em.body, "{label}:");
    let (t, v, a) = (from_lane(em, &to, &k), from_lane(em, &vals, &k), from_lane(em, &act, &k));
    for (h, r) in out.iter().enumerate() {
        let (me, p) = (em.t(), em.p());
        em.line(format!("add.u32 {me}, %lane, {}; setp.eq.u32 {p}, {t}, {me}", 32 * h));
        em.line(format!("setp.ne.and.u32 {p}, {a}, 0, {p}; @{p} mov.b32 {r}, {v}"));
    }
    let p = em.p();
    em.line(format!("add.u32 {k}, {k}, 1; setp.lt.u32 {p}, {k}, {lanes}; @{p} bra.uni {label}"));
    for (h, r) in out.iter().enumerate() {
        let e = em.exec(h);
        put_vector(em, i.dst, h, r, Ty::B32, &e)?;
    }
    Ok(())
}

/// Whether source lane `lane`'s exec bit is set (`%s[EXEC]` / `%s[EXEC + 1]`), as a predicate.
pub(super) fn lane_active(em: &mut Em, lane: &str) -> String {
    let (w, p) = (em.t(), em.p());
    if em.halves == 2 {
        em.line(format!("setp.ge.u32 {p}, {lane}, 32; selp.b32 {w}, %s{}, %s{EXEC}, {p}", EXEC + 1));
    } else {
        em.line(format!("mov.b32 {w}, %s{EXEC}"));
    }
    let bit = em.t();
    em.line(format!(
        "and.b32 {bit}, {lane}, 31; shr.b32 {w}, {w}, {bit}; and.b32 {w}, {w}, 1; setp.ne.u32 {p}, {w}, 0"
    ));
    p
}

/// A transposing read of `w`-bit elements, `bits` a lane, from LDS (`ds_read_b96_tr_b6`, `ds_load_tr6_b96`) or
/// global memory (gfx1250's `global_load_tr{4,6,8,16}_b*`), in `gfx9::transpose_read`'s layout (lane `i` takes as
/// its element `k` the element `i % n` of lane `16 * (i / 16) + k * 16 / n + i % 16 / n`, `n = bits / w`); the 6-bit
/// and global ones are taken to follow it, as the ISA describes the 6-bit one only as the 4-bit one's K values.
/// Elements are read a byte at a time where their source lane's address says, a global one only where that lane is
/// active.
pub(super) fn transpose(em: &mut Em, i: &Inst, w: u32, bits: u32, global: bool) -> Result<()> {
    let Operand::V(d) = i.dst else { return unsupported("transposing load destination") };
    for h in 0..em.halves {
        let e = em.exec(h);
        let args = if global {
            let (a, lo, hi) = (address(em, i, h)?, em.t(), em.t());
            em.line(format!("mov.b64 {{{lo}, {hi}}}, {a}"));
            vec![lo, hi]
        } else {
            let Operand::V(addr) = i.src[0] else { return unsupported("LDS address") };
            let a = lds_address(em, addr, h);
            em.line(format!("add.u32 {a}, {a}, {}", i.imm));
            vec![a]
        };
        let name = format!("zlocm_{}_tr{w}_b{bits}", if global { "global" } else { "ds" });
        let out = em.outline(&name, &args, Some(&e), false, |em| transpose_body(em, w, bits, global))?;
        for (j, r) in out.iter().enumerate() {
            put_vector(em, Operand::V(d + j as u16), h, r, Ty::B32, &e)?;
        }
    }
    Ok(())
}

fn transpose_body(em: &mut Em, w: u32, bits: u32, global: bool) -> Result<Vec<String>> {
    let n = bits / w;
    let (group, bit, src, q, b0, b1, v, x) = (em.t(), em.t(), em.t(), em.p(), em.t(), em.t(), em.t(), em.t());
    em.line(format!("and.b32 {group}, %lane, 15; shr.u32 {group}, {group}, {}", n.trailing_zeros()));
    em.line(format!("and.b32 {src}, %lane, 16; add.u32 {group}, {group}, {src}"));
    // The element's first bit in its lane's data; the byte it starts in, and whether it reaches the next.
    let (byte, shift, two) = (em.t(), em.t(), em.p());
    em.line(format!("rem.u32 {bit}, %lane, {n}; mul.lo.u32 {bit}, {bit}, {w}"));
    em.line(format!(
        "shr.u32 {byte}, {bit}, 3; and.b32 {shift}, {bit}, 7; setp.gt.u32 {two}, {shift}, {}",
        8 - w.min(8)
    ));
    if w == 16 {
        em.line(format!("setp.eq.u32 {two}, 0, 0"));
    }
    let out: Vec<String> = (0..bits / 32).map(|_| em.t()).collect();
    let active = em.t();
    em.line(format!("selp.b32 {active}, 1, 0, %ex0"));
    for k in 0..n {
        em.line(format!("add.u32 {src}, {group}, {}", k * 16 / n));
        em.line(format!("mov.b32 {b0}, 0; mov.b32 {b1}, 0"));
        if global {
            let (lo, hi, a, act) = (em.t(), em.t(), em.d(), em.t());
            let (al, ah) = (em.v(0, 0), em.v(1, 0));
            em.line(format!(
                "shfl.sync.idx.b32 {lo}, {al}, {src}, 31, -1; shfl.sync.idx.b32 {hi}, {ah}, {src}, 31, -1"
            ));
            em.line(format!("shfl.sync.idx.b32 {act}, {active}, {src}, 31, -1"));
            em.line(format!("setp.ne.u32 {q}, {act}, 0; and.pred {q}, {q}, %ex0"));
            em.line(format!("mov.b64 {a}, {{{lo}, {hi}}}"));
            let wide = em.d();
            em.line(format!("cvt.u64.u32 {wide}, {byte}; add.u64 {a}, {a}, {wide}"));
            em.line(format!(
                "@{q} ld.global.u8 {b0}, [{a}]; and.pred {q}, {q}, {two}; @{q} ld.global.u8 {b1}, [{a}+1]"
            ));
        } else {
            let (at, av) = (em.t(), em.v(0, 0));
            em.line(format!("shfl.sync.idx.b32 {at}, {av}, {src}, 31, -1; add.u32 {at}, {at}, {byte}"));
            for (j, b) in [&b0, &b1].into_iter().enumerate() {
                em.line(format!("add.u32 {x}, {at}, {j}; setp.lt.u32 {q}, {x}, %ldsend; and.pred {q}, {q}, %ex0"));
                if j == 1 {
                    em.line(format!("and.pred {q}, {q}, {two}"));
                }
                let (space, xa) = em.lds_at(&x);
                em.line(format!("@{q} ld{space}.u8 {b}, [{xa}]"));
            }
        }
        em.line(format!("shl.b32 {b1}, {b1}, 8; or.b32 {v}, {b0}, {b1}; shr.u32 {v}, {v}, {shift}"));
        let (at, o) = (k * w, &out[(k * w / 32) as usize]);
        let fits = (at % 32 + w).min(32) - at % 32;
        if at % 32 == 0 {
            em.line(format!("and.b32 {o}, {v}, {}", (1u64 << w) - 1));
        } else {
            em.line(format!("bfi.b32 {o}, {v}, {o}, {}, {fits}", at % 32));
        }
        if fits < w {
            // A 6-bit element straddling two words: its high bits begin the next.
            let next = &out[(at / 32 + 1) as usize];
            em.line(format!("shr.u32 {next}, {v}, {fits}; and.b32 {next}, {next}, {}", (1u32 << (w - fits)) - 1));
        }
    }
    Ok(out)
}

/// gfx1250's memory instructions with no GFX9 counterpart; false for others.
pub(crate) fn gfx12(em: &mut Em, i: &Inst) -> Result<bool> {
    let n = i.name;
    let as_load = |name: &'static str| Inst { name, ..i.clone() };
    match n {
        // Loads that also watch their cache line for `s_monitor_sleep`, which waits for nothing here.
        "flat_load_monitor_b32" => flat(em, &as_load("flat_load_dword"))?,
        "flat_load_monitor_b64" => flat(em, &as_load("flat_load_dwordx2"))?,
        "flat_load_monitor_b128" => flat(em, &as_load("flat_load_dwordx4"))?,
        // A cluster is the workgroup (no launch makes clusters), so a cluster load is a load of the workgroup's.
        "global_load_monitor_b32" | "cluster_load_b32" => flat(em, &as_load("global_load_dword"))?,
        "global_load_monitor_b64" | "cluster_load_b64" => flat(em, &as_load("global_load_dwordx2"))?,
        "global_load_monitor_b128" | "cluster_load_b128" => flat(em, &as_load("global_load_dwordx4"))?,
        "cluster_load_async_to_lds_b8" => async_lds(em, &as_load("global_load_async_to_lds_b8"))?,
        "cluster_load_async_to_lds_b32" => async_lds(em, &as_load("global_load_async_to_lds_b32"))?,
        "cluster_load_async_to_lds_b64" => async_lds(em, &as_load("global_load_async_to_lds_b64"))?,
        "cluster_load_async_to_lds_b128" => async_lds(em, &as_load("global_load_async_to_lds_b128"))?,
        // The tensor data mover finishes each copy as its instruction runs: no state to save, nothing to stop.
        "tensor_save" | "tensor_stop" => {}
        "global_load_tr4_b64" => transpose(em, i, 4, 64, true)?,
        "global_load_tr6_b96" => transpose(em, i, 6, 96, true)?,
        "global_load_tr8_b64" => transpose(em, i, 8, 64, true)?,
        "global_load_tr16_b128" => transpose(em, i, 16, 128, true)?,
        "global_load_block" | "scratch_load_block" | "global_store_block" | "scratch_store_block" => block(em, i)?,
        "global_load_addtid_b32" | "global_store_addtid_b32" => addtid(em, i)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// `*_load_block` / `*_store_block`: VGPR `k` of the 32 from the data register is loaded or stored, at the lane's
/// address plus 4k, when bit `k` of M0 is set, as LLVM's block spills of callee-saved VGPRs use them.
fn block(em: &mut Em, i: &Inst) -> Result<()> {
    let load = i.name.contains("load");
    let Operand::V(d) = (if load { i.dst } else { i.src[1] }) else { return unsupported("block data register") };
    let space = if i.format == Format::Scratch {
        em.uses_scratch = true;
        ".local"
    } else {
        ".global"
    };
    for h in 0..em.halves {
        let (a, e) = (address(em, i, h)?, em.exec(h));
        for k in 0..32u16 {
            let (t, p, r) = (em.t(), em.p(), em.v(d + k, h));
            em.line(format!("and.b32 {t}, %s{M0}, {}; setp.ne.u32 {p}, {t}, 0; and.pred {p}, {p}, {e}", 1u32 << k));
            mem_access(em, &p, space, &a, 4 * k as i32, &r, "b32", load);
        }
    }
    Ok(())
}

/// `global_{load,store}_addtid_b32`: each lane's dword at the SGPR pair's address (0 for none) plus the offset plus
/// 4 x its lane number, as `ds_read_addtid_b32` addresses LDS.
fn addtid(em: &mut Em, i: &Inst) -> Result<()> {
    let load = i.name.contains("load");
    let Operand::V(d) = (if load { i.dst } else { i.src[1] }) else { return unsupported("add-tid data register") };
    for h in 0..em.halves {
        let (a, l, e, r) = (em.d(), em.t(), em.exec(h), em.v(d, h));
        match i.src[2] {
            Operand::S(s) => em.line(format!("mov.b64 {a}, {{%s{s}, %s{}}}", s + 1)),
            _ => em.line(format!("mov.b64 {a}, 0")),
        }
        let off = em.d();
        em.line(format!("add.u32 {l}, %lane, {}", 32 * h));
        em.line(format!("mul.wide.u32 {off}, {l}, 4; add.u64 {a}, {a}, {off}"));
        let space = coherence(i, load).map_or(".global".to_string(), |o| format!("{o}.global"));
        mem_access(em, &e, &space, &a, i.imm, &r, "b32", load);
    }
    Ok(())
}

/// The bits of component `c` of each data format (index: DFMT), by a code (`WIDTH`), 3 bits a format.
const COMPONENT: [u64; 4] = {
    // Component widths, LSB first; names list them MSB first (10_11_11 is x, y of 11 bits, z of 10), as Mesa's
    // ac_formats maps PIPE_FORMAT_R11G11B10_FLOAT to BUF_DATA_FORMAT_10_11_11.
    const W: [[u32; 4]; 16] = [
        [0; 4],
        [8, 0, 0, 0],
        [16, 0, 0, 0],
        [8, 8, 0, 0],
        [32, 0, 0, 0],
        [16, 16, 0, 0],
        [11, 11, 10, 0],
        [10, 11, 11, 0],
        [2, 10, 10, 10],
        [10, 10, 10, 2],
        [8, 8, 8, 8],
        [32, 32, 0, 0],
        [16, 16, 16, 16],
        [32, 32, 32, 0],
        [32, 32, 32, 32],
        [0; 4],
    ];
    let mut t = [0u64; 4];
    let mut c = 0;
    while c < 4 {
        let mut f = 0;
        while f < 16 {
            let code = match W[f][c] {
                0 => 0,
                2 => 1,
                8 => 2,
                10 => 3,
                11 => 4,
                16 => 5,
                _ => 6,
            };
            t[c] |= code << (3 * f);
            f += 1;
        }
        c += 1;
    }
    t
};
/// The widths the codes of `COMPONENT` stand for, 6 bits each.
const WIDTH: u64 = 2 << 6 | 8 << 12 | 10 << 18 | 11 << 24 | 16 << 30 | 32 << 36;
/// Each data format's element bytes, 4 bits each (15 for 16).
const BYTES: u64 = {
    let b = [0u64, 1, 2, 2, 4, 4, 4, 4, 4, 4, 4, 8, 8, 12, 15, 0];
    let mut t = 0;
    let mut f = 0;
    while f < 16 {
        t |= b[f] << (4 * f);
        f += 1;
    }
    t
};
/// The destination selects that leave a format's components in place (X, Y, Z, W; absent ones read 0).
const IDENTITY: u32 = 4 | 5 << 3 | 6 << 6 | 7 << 9;

/// The element bytes of the format in `fmt` (a resource's word 3 layout: DFMT in bits 18:15).
fn element_bytes(em: &mut Em, fmt: &str) -> String {
    let (s, d, p) = (em.t(), em.d(), em.p());
    em.line(format!("bfe.u32 {s}, {fmt}, 15, 4; shl.b32 {s}, {s}, 2; shr.b64 {d}, {BYTES}, {s}; cvt.u32.u64 {s}, {d}"));
    em.line(format!("and.b32 {s}, {s}, 15; setp.eq.u32 {p}, {s}, 15; @{p} mov.b32 {s}, 16"));
    s
}

/// Per component of the format in `fmt`: its width (0 when absent) and first bit, in new temporaries.
fn layout(em: &mut Em, fmt: &str) -> Vec<(String, String)> {
    let (dfmt, d, at) = (em.t(), em.d(), em.t());
    em.line(format!("bfe.u32 {dfmt}, {fmt}, 15, 4; mul.lo.u32 {dfmt}, {dfmt}, 3; mov.b32 {at}, 0"));
    (0..4)
        .map(|c| {
            let (w, off) = (em.t(), em.t());
            em.line(format!("shr.b64 {d}, {}, {dfmt}; cvt.u32.u64 {w}, {d}; and.b32 {w}, {w}, 7", COMPONENT[c]));
            em.line(format!(
                "mul.lo.u32 {w}, {w}, 6; shr.b64 {d}, {WIDTH}, {w}; cvt.u32.u64 {w}, {d}; and.b32 {w}, {w}, 63"
            ));
            em.line(format!("mov.b32 {off}, {at}; add.u32 {at}, {at}, {w}"));
            (w, off)
        })
        .collect()
}

/// Whether NFMT (bits 14:12 of `fmt`) makes floats: unorm, snorm, uscaled, sscaled, float.
fn float_format(em: &mut Em, fmt: &str) -> (String, String) {
    let (nfmt, p, q) = (em.t(), em.p(), em.p());
    em.line(format!("bfe.u32 {nfmt}, {fmt}, 12, 3; setp.lt.u32 {p}, {nfmt}, 4; setp.eq.u32 {q}, {nfmt}, 7"));
    em.line(format!("or.pred {p}, {p}, {q}"));
    (nfmt, p)
}

/// An unsigned float of 5 exponent and `m` mantissa bits (the 10- and 11-bit formats) as f32 bits.
fn from_small(em: &mut Em, raw: &str, m: u32) -> String {
    let (e, man, r, f, p) = (em.t(), em.t(), em.t(), em.t(), em.p());
    em.line(format!("shr.u32 {e}, {raw}, {m}; and.b32 {e}, {e}, 31; and.b32 {man}, {raw}, {}", (1 << m) - 1));
    em.line(format!(
        "add.u32 {r}, {e}, 112; shl.b32 {r}, {r}, 23; shl.b32 {f}, {man}, {}; or.b32 {r}, {r}, {f}",
        23 - m
    ));
    em.line(format!("setp.eq.u32 {p}, {e}, 31; @{p} or.b32 {r}, {f}, 0x7F800000"));
    // Denormal: mantissa x 2^-(14 + m), exactly.
    em.line(format!(
        "setp.eq.u32 {p}, {e}, 0; cvt.rn.f32.u32 {f}, {man}; mul.rn.f32 {f}, {f}, 0f{:08X}; @{p} mov.b32 {r}, {f}",
        ((127 - 14 - m) << 23)
    ));
    r
}

/// f32 `x` as an unsigned float of 5 exponent and `m` mantissa bits, rounded to nearest even once: q = x / ulp
/// rounded, its ulp from x's exponent (at least that of the smallest normal), carries moving the exponent on;
/// negative values and -0 give 0, NaN all ones, past the largest finite infinity.
fn to_small(em: &mut Em, x: &str, m: u32) -> String {
    let (b, e, s, q, r, p) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.p());
    em.line(format!("mov.b32 {b}, {x}; bfe.u32 {e}, {b}, 23, 8; max.s32 {e}, {e}, 113"));
    // The scale 2^(m - (e - 127)) as f32 bits: exponent 127 + m - e + 127.
    em.line(format!("sub.s32 {s}, {}, {e}; shl.b32 {s}, {s}, 23; mul.rn.f32 {s}, {x}, {s}", 254 + m));
    em.line(format!("cvt.rni.u32.f32 {q}, {s}; sub.u32 {r}, {e}, 112; shl.b32 {r}, {r}, {m}; add.u32 {r}, {r}, {q}"));
    em.line(format!("sub.u32 {r}, {r}, {}; min.u32 {r}, {r}, {}", 1 << m, 31 << m));
    em.line(format!("setp.lt.s32 {p}, {b}, 0; @{p} mov.b32 {r}, 0"));
    em.line(format!("testp.notanumber.f32 {p}, {x}; @{p} mov.b32 {r}, {}", (32 << m) - 1));
    r
}

/// The body of `zlocm_fmt_ld[16]`: the element's dwords (`%v0_0` to `%v3_0`), the format word (`%v4_0`) and whether
/// it is in range (`%v5_0`) to the four values the destination selects pick (16-bit ones with `d16`). Components are
/// converted as the CDNA4 ISA says (unorm `x / (2^n - 1)`, snorm `max(x / (2^(n-1) - 1), -1)`, scaled ones as
/// floats, integers extended, floats from f16 or the 10- and 11-bit forms; 32-bit components as they are; an
/// integer-only width with NFMT float as the integer); selects pick 0, 1 (1.0 for float formats) or a component
/// (absent ones 0); out of range every component is 0. With d16 floats are rounded to f16, integers keep 16 bits.
fn format_load(em: &mut Em, d16: bool) -> Result<Vec<String>> {
    let words: Vec<String> = (0..4).map(|k| em.v(k, 0)).collect();
    let (fmt, ok) = (em.v(4, 0), em.v(5, 0));
    let parts = layout(em, &fmt);
    let (nfmt, is_float) = float_format(em, &fmt);
    let (inside, p, q) = (em.p(), em.p(), em.p());
    em.line(format!("setp.ne.u32 {inside}, {ok}, 0"));
    let comps: Vec<String> = parts
        .iter()
        .map(|(w, off)| {
            let (word, sh, raw, s, v, f, lim) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.t(), em.t());
            em.line(format!("shr.u32 {sh}, {off}, 5; mov.b32 {word}, {}", words[0]));
            for (k, wk) in words.iter().enumerate().skip(1) {
                em.line(format!("setp.eq.u32 {p}, {sh}, {k}; @{p} mov.b32 {word}, {wk}"));
            }
            em.line(format!("and.b32 {sh}, {off}, 31; bfe.u32 {raw}, {word}, {sh}, {w}; bfe.s32 {s}, {word}, {sh}, {w}"));
            // By NFMT: 0 unorm, 1 snorm, 2 uscaled, 3 sscaled, 4 uint, 5 sint, 7 float.
            em.line(format!("mov.b32 {v}, {raw}; setp.eq.u32 {p}, {nfmt}, 5; @{p} mov.b32 {v}, {s}"));
            em.line(format!("shl.b32 {lim}, 1, {w}; sub.u32 {lim}, {lim}, 1; cvt.rn.f32.u32 {lim}, {lim}"));
            em.line(format!("cvt.rn.f32.u32 {f}, {raw}; div.rn.f32 {f}, {f}, {lim}; setp.eq.u32 {p}, {nfmt}, 0; @{p} mov.b32 {v}, {f}"));
            em.line(format!("sub.u32 {lim}, {w}, 1; shl.b32 {lim}, 1, {lim}; sub.u32 {lim}, {lim}, 1; cvt.rn.f32.u32 {lim}, {lim}"));
            em.line(format!(
                "cvt.rn.f32.s32 {f}, {s}; div.rn.f32 {f}, {f}, {lim}; max.f32 {f}, {f}, 0fBF800000; setp.eq.u32 {p}, {nfmt}, 1; @{p} mov.b32 {v}, {f}"
            ));
            em.line(format!("cvt.rn.f32.u32 {f}, {raw}; setp.eq.u32 {p}, {nfmt}, 2; @{p} mov.b32 {v}, {f}"));
            em.line(format!("cvt.rn.f32.s32 {f}, {s}; setp.eq.u32 {p}, {nfmt}, 3; @{p} mov.b32 {v}, {f}"));
            em.line(format!("setp.eq.u32 {p}, {nfmt}, 7; setp.eq.and.u32 {q}, {w}, 16, {p}"));
            em.line(format!("{{ .reg .b16 %h; cvt.u16.u32 %h, {raw}; cvt.f32.f16 {f}, %h; }} @{q} mov.b32 {v}, {f}"));
            for (bits, m) in [(11, 6), (10, 5)] {
                let r = from_small(em, &raw, m);
                em.line(format!("setp.eq.and.u32 {q}, {w}, {bits}, {p}; @{q} mov.b32 {v}, {r}"));
            }
            em.line(format!("setp.eq.u32 {p}, {w}, 32; @{p} mov.b32 {v}, {raw}"));
            em.line(format!("setp.eq.u32 {p}, {w}, 0; or.pred {p}, {p}, !{inside}; @{p} mov.b32 {v}, 0"));
            v
        })
        .collect();
    let one = em.t();
    em.line(format!("selp.b32 {one}, 0f3F800000, 1, {is_float}"));
    let out: Vec<String> = (0..4)
        .map(|j| {
            let (sel, v) = (em.t(), em.t());
            em.line(format!("bfe.u32 {sel}, {fmt}, {}, 3; mov.b32 {v}, 0", 3 * j));
            em.line(format!("setp.eq.u32 {p}, {sel}, 1; @{p} mov.b32 {v}, {one}"));
            for (c, x) in comps.iter().enumerate() {
                em.line(format!("setp.eq.u32 {p}, {sel}, {}; @{p} mov.b32 {v}, {x}", 4 + c));
            }
            if d16 {
                let h = em.t();
                em.line(format!("{{ .reg .b16 %h; cvt.rn.f16.f32 %h, {v}; cvt.u32.u16 {h}, %h; }}"));
                em.line(format!("and.b32 {v}, {v}, 0xFFFF; @{is_float} mov.b32 {v}, {h}"));
            }
            v
        })
        .collect();
    Ok(out)
}

/// The body of `zlocm_fmt_st[16]`: four values (`%v0_0` to `%v3_0`; f16 or 16-bit integers with `d16`), the format
/// word (`%v4_0`) and how many the instruction stores (`%v5_0`) to the element's four dwords and a mask of the bytes
/// to write (those of the components stored and present in the format). The ISA does not say how values are
/// converted to a format; this takes the rules of the D3D formats AMD's hardware serves: floats clamped to a
/// normalized format's range (NaN 0) and rounded to nearest even, likewise to a scaled one's, integers keep their low
/// bits, floats to f16 or the 10- and 11-bit forms rounded to nearest even; 32-bit components as they are.
fn format_store(em: &mut Em, d16: bool) -> Result<Vec<String>> {
    let (fmt, count) = (em.v(4, 0), em.v(5, 0));
    let parts = layout(em, &fmt);
    let (nfmt, is_float) = float_format(em, &fmt);
    let words: Vec<String> = (0..4).map(|_| em.t()).collect();
    let mask = em.t();
    em.line(format!("mov.b32 {mask}, 0"));
    for w in &words {
        em.line(format!("mov.b32 {w}, 0"));
    }
    let (p, q) = (em.p(), em.p());
    for (c, (w, off)) in parts.iter().enumerate() {
        let mut x = em.v(c as u16, 0);
        if d16 {
            // A float format's halves are f16; an integer's are taken as their bits.
            let f = em.t();
            em.line(format!("{{ .reg .b16 %h; cvt.u16.u32 %h, {x}; cvt.f32.f16 {f}, %h; }}"));
            em.line(format!("@!{is_float} and.b32 {f}, {x}, 0xFFFF"));
            x = f;
        }
        let (v, lim, f, t) = (em.t(), em.t(), em.t(), em.t());
        em.line(format!("mov.b32 {v}, {x}"));
        // unorm, snorm.
        em.line(format!("shl.b32 {lim}, 1, {w}; sub.u32 {lim}, {lim}, 1; cvt.rn.f32.u32 {f}, {lim}"));
        em.line(format!("cvt.sat.f32.f32 {t}, {x}; mul.rn.f32 {t}, {t}, {f}; cvt.rni.u32.f32 {t}, {t}"));
        em.line(format!("setp.eq.u32 {p}, {nfmt}, 0; @{p} mov.b32 {v}, {t}"));
        em.line(format!(
            "sub.u32 {lim}, {w}, 1; shl.b32 {lim}, 1, {lim}; sub.u32 {lim}, {lim}, 1; cvt.rn.f32.u32 {f}, {lim}"
        ));
        em.line(format!("max.f32 {t}, {x}, 0fBF800000; min.f32 {t}, {t}, 0f3F800000; mul.rn.f32 {t}, {t}, {f}"));
        em.line(format!("testp.notanumber.f32 {q}, {x}; @{q} mov.b32 {t}, 0; cvt.rni.s32.f32 {t}, {t}"));
        em.line(format!("setp.eq.u32 {p}, {nfmt}, 1; @{p} mov.b32 {v}, {t}"));
        // uscaled, sscaled: saturating conversions (NaN 0), clamped to the width.
        em.line(format!(
            "shl.b32 {lim}, 1, {w}; sub.u32 {lim}, {lim}, 1; cvt.rni.u32.f32 {t}, {x}; min.u32 {t}, {t}, {lim}"
        ));
        em.line(format!("setp.eq.u32 {p}, {nfmt}, 2; @{p} mov.b32 {v}, {t}"));
        em.line(format!(
            "sub.u32 {lim}, {w}, 1; shl.b32 {lim}, 1, {lim}; sub.s32 {f}, 0, {lim}; sub.u32 {lim}, {lim}, 1; cvt.rni.s32.f32 {t}, {x}"
        ));
        em.line(format!(
            "min.s32 {t}, {t}, {lim}; max.s32 {t}, {t}, {f}; setp.eq.u32 {p}, {nfmt}, 3; @{p} mov.b32 {v}, {t}"
        ));
        // float.
        em.line(format!("setp.eq.u32 {p}, {nfmt}, 7; setp.eq.and.u32 {q}, {w}, 16, {p}"));
        em.line(format!("{{ .reg .b16 %h; cvt.rn.f16.f32 %h, {x}; cvt.u32.u16 {t}, %h; }} @{q} mov.b32 {v}, {t}"));
        for (bits, m) in [(11, 6), (10, 5)] {
            let r = to_small(em, &x, m);
            em.line(format!("setp.eq.and.u32 {q}, {w}, {bits}, {p}; @{q} mov.b32 {v}, {r}"));
        }
        em.line(format!("setp.eq.u32 {p}, {w}, 32; @{p} mov.b32 {v}, {x}"));
        // Into its word, and its bytes into the mask, if stored and present.
        let (sh, word, bytes, end) = (em.t(), em.t(), em.t(), em.t());
        em.line(format!("setp.ne.u32 {p}, {w}, 0; setp.gt.and.u32 {p}, {count}, {c}, {p}"));
        em.line(format!("shr.u32 {word}, {off}, 5; and.b32 {sh}, {off}, 31"));
        em.line(format!("setp.lt.u32 {q}, {w}, 32; @{q} bfe.u32 {v}, {v}, 0, {w}; shl.b32 {v}, {v}, {sh}"));
        for (k, wk) in words.iter().enumerate() {
            em.line(format!("setp.eq.and.u32 {q}, {word}, {k}, {p}; @{q} or.b32 {wk}, {wk}, {v}"));
        }
        // Bytes off / 8 to (off + w + 7) / 8.
        em.line(format!(
            "add.u32 {end}, {off}, {w}; add.u32 {end}, {end}, 7; shr.u32 {end}, {end}, 3; shr.u32 {sh}, {off}, 3"
        ));
        em.line(format!(
            "shl.b32 {bytes}, 1, {end}; sub.u32 {bytes}, {bytes}, 1; shl.b32 {end}, 1, {sh}; sub.u32 {end}, {end}, 1"
        ));
        em.line(format!("xor.b32 {bytes}, {bytes}, {end}; @{p} or.b32 {mask}, {mask}, {bytes}"));
    }
    let mut out = words;
    out.push(mask);
    Ok(out)
}

/// Typed buffer accesses: `buffer_{load,store}_format_*` (format and destination selects from the resource) and
/// `tbuffer_*` (format from the instruction, selects the identity), d16 forms two 16-bit values to a register. An
/// element is in or out of range whole, as the ISA's range checks say of format instructions; out of range a load
/// reads 0 (1 where a select asks for it), a store writes nothing. A load to LDS (`format_x`) writes its dword.
pub(super) fn typed(em: &mut Em, i: &Inst) -> Result<()> {
    let name = i.name;
    let load = name.contains("_load_");
    let d16 = name.contains("_d16");
    let hi = name.contains("_d16_hi");
    let n = name.rsplit_once('_').map_or(0, |(_, s)| s.len());
    if !matches!(i.src[0], Operand::V(_)) || n == 0 || n > 4 {
        return unsupported("typed buffer access");
    }
    let Operand::V(d) = i.dst else { return unsupported("typed buffer data register") };
    let space = coherence(i, load).map_or(".global".to_string(), |o| format!("{o}.global"));
    let (dfmt, nfmt) = ((i.imm >> 16) & 15, (i.imm >> 20) & 7);
    // MTBUF keeps its format above the 12-bit offset.
    let i = &Inst { imm: i.imm & 0xFFF, ..i.clone() };
    let res: Resource = resource(em, i)?;
    let fmt = em.t();
    match i.format {
        Format::Mtbuf => em.line(format!("mov.b32 {fmt}, {}", (dfmt << 15 | nfmt << 12) as u32 | IDENTITY)),
        _ => {
            let Operand::S(r) = i.src[1] else { return unsupported("buffer resource") };
            em.line(format!("mov.b32 {fmt}, %s{}", r + 3));
        }
    }
    let size = element_bytes(em, &fmt);
    // `locate`'s range check adds the size to a 64-bit end.
    let wide = em.d();
    em.line(format!("cvt.u64.u32 {wide}, {size}"));
    let lds = i.mods.flags & 8 != 0;
    let suffix = if d16 { "16" } else { "" };
    let regs = |k: usize| d + if d16 { k / 2 } else { k } as u16;
    for h in 0..em.halves {
        let (a, _, ok) = locate(em, i, &res, h, 1, &wide);
        let e = em.exec(h);
        let go = em.p();
        // A disabled format (0 bytes) is never in range.
        em.line(format!("and.pred {go}, {e}, {}; setp.ne.and.u32 {go}, {size}, 0, {go}", ok[0]));
        let space = space.as_str();
        if load {
            let words: Vec<String> = (0..4).map(|_| em.t()).collect();
            for (k, w) in words.iter().enumerate() {
                let p = em.p();
                em.line(format!("mov.b32 {w}, 0; setp.ge.and.u32 {p}, {size}, {}, {go}", 4 * k + 4));
                mem_access(em, &p, space, &a, 4 * k as i32, w, "b32", true);
                if k == 0 {
                    for (bytes, ty) in [(1, "u8"), (2, "u16")] {
                        em.line(format!("setp.eq.and.u32 {p}, {size}, {bytes}, {go}"));
                        mem_access(em, &p, space, &a, 0, w, ty, true);
                    }
                }
            }
            let inside = em.t();
            em.line(format!("selp.b32 {inside}, 1, 0, {go}"));
            let mut args = words;
            args.extend([fmt.clone(), inside]);
            let vals = em.outline(&format!("zlocm_fmt_ld{suffix}"), &args, None, false, |em| format_load(em, d16))?;
            if lds {
                let l = lds_destination(em, i.imm & 0xFFF, 1, h);
                let (end, w) = (em.t(), em.p());
                em.line(format!("add.u32 {end}, {l}, 4; setp.le.u32 {w}, {end}, %ldsend; and.pred {w}, {w}, {e}"));
                let (sp, la) = em.lds_at(&l);
                em.line(format!("@{w} st{sp}.b32 [{la}], {}", vals[0]));
                continue;
            }
            for (k, v) in vals.iter().enumerate().take(n).step_by(if d16 { 2 } else { 1 }) {
                if !d16 {
                    put_vector(em, Operand::V(regs(k)), h, v, Ty::B32, &e)?;
                    continue;
                }
                // Two components a register, low half first (d16_hi: the high half); a half not loaded stays.
                let (r, t) = (em.v(regs(k), h), em.t());
                em.line(format!("bfi.b32 {t}, {v}, {r}, {}, 16", if hi { 16 } else { 0 }));
                if k + 1 < n {
                    em.line(format!("bfi.b32 {t}, {}, {t}, 16, 16", vals[k + 1]));
                }
                put_vector(em, Operand::V(regs(k)), h, &t, Ty::B32, &e)?;
            }
        } else {
            let mut args = Vec::new();
            for k in 0..4 {
                let v = em.t();
                if k >= n {
                    em.line(format!("mov.b32 {v}, 0"));
                } else {
                    let r = src32(em, Operand::V(regs(k)), h, Ty::B32)?;
                    match (d16, hi || k % 2 == 1) {
                        (false, _) => em.line(format!("mov.b32 {v}, {r}")),
                        (true, false) => em.line(format!("and.b32 {v}, {r}, 0xFFFF")),
                        (true, true) => em.line(format!("shr.u32 {v}, {r}, 16")),
                    }
                }
                args.push(v);
            }
            let count = em.t();
            em.line(format!("mov.b32 {count}, {n}"));
            args.extend([fmt.clone(), count]);
            let out = em.outline(&format!("zlocm_fmt_st{suffix}"), &args, None, false, |em| format_store(em, d16))?;
            let mask = &out[4];
            for (k, w) in out[..4].iter().enumerate() {
                let (m, whole, p) = (em.t(), em.p(), em.p());
                em.line(format!("bfe.u32 {m}, {mask}, {}, 4; setp.eq.and.u32 {whole}, {m}, 15, {go}", 4 * k));
                mem_access(em, &whole, space, &a, 4 * k as i32, w, "b32", false);
                for b in 0..4 {
                    let t = em.t();
                    em.line(format!(
                        "bfe.u32 {t}, {m}, {b}, 1; setp.ne.and.u32 {p}, {t}, 0, {go}; and.pred {p}, {p}, !{whole}"
                    ));
                    em.line(format!("shr.u32 {t}, {w}, {}", 8 * b));
                    mem_access(em, &p, space, &a, (4 * k + b) as i32, &t, "b8", false);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/memory.rs"]
mod tests;
