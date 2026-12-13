//! GFX12 (gfx1250) instructions. Those GFX9 also has, under another name, are renamed to it as they are decoded
//! (`lower`); the GFX9 translation then does them, with one lane per thread (wave32). The rest are here.

use crate::gfx9;
use crate::{Em, Result, unsupported};
use std::fmt::Write;
use zlocm_isa::gfx9::{Format, Inst, Operand};
use zlocm_isa::gfx12::NULL;

/// The scalar register a write to GFX12's null register goes to: one GFX12 code cannot name, so nothing reads it.
const DISCARD: u8 = 125;

/// Names the GFX9 translation knows beyond gfx950's own instructions: the wave32 forms of exec mask operations.
const EXTRA: &[&str] = &[
    "s_andn2_saveexec_b32",
    "s_orn2_saveexec_b32",
    "s_andn1_saveexec_b32",
    "s_orn1_saveexec_b32",
    "s_andn1_wrexec_b32",
    "s_andn2_wrexec_b32",
];

/// GFX12 mnemonics whose GFX9 instruction has a name the patterns of `candidate` do not make.
#[rustfmt::skip]
const RENAMED: &[(&str, &str)] = &[
    ("s_add_co_ci_u32", "s_addc_u32"), ("s_sub_co_ci_u32", "s_subb_u32"), ("s_addk_co_i32", "s_addk_i32"),
    ("s_get_pc_i64", "s_getpc_b64"), ("s_set_pc_i64", "s_setpc_b64"), ("s_swap_pc_i64", "s_swappc_b64"),
    ("s_call_i64", "s_call_b64"), ("s_rfe_i64", "s_rfe_b64"),
    ("s_clz_i32_u32", "s_flbit_i32_b32"), ("s_clz_i32_u64", "s_flbit_i32_b64"), ("s_cls_i32", "s_flbit_i32"),
    ("s_cls_i32_i64", "s_flbit_i32_i64"), ("s_ctz_i32_b32", "s_ff1_i32_b32"), ("s_ctz_i32_b64", "s_ff1_i32_b64"),
    ("v_add_co_ci_u32", "v_addc_co_u32"), ("v_sub_co_ci_u32", "v_subb_co_u32"),
    ("v_subrev_co_ci_u32", "v_subbrev_co_u32"), ("v_mad_co_u64_u32", "v_mad_u64_u32"),
    ("v_mad_co_i64_i32", "v_mad_i64_i32"), ("v_mul_dx9_zero_f32", "v_mul_legacy_f32"),
    ("v_clz_i32_u32", "v_ffbh_u32"), ("v_ctz_i32_b32", "v_ffbl_b32"), ("v_cls_i32", "v_ffbh_i32"),
    ("v_cvt_nearest_i32_f32", "v_cvt_rpi_i32_f32"), ("v_cvt_floor_i32_f32", "v_cvt_flr_i32_f32"),
    ("v_cvt_pk_rtz_f16_f32", "v_cvt_pkrtz_f16_f32"), ("v_dot2acc_f32_f16", "v_dot2c_f32_f16"),
    ("v_dot2acc_f32_bf16", "v_dot2c_f32_bf16"), ("v_add_nc_i32", "v_add_i32"), ("v_sub_nc_i32", "v_sub_i32"),
];

/// The GFX9 name a GFX12 mnemonic's patterns make: GFX12 renamed many instructions systematically (sizes as
/// `b32` for `dword`, `load`/`store` for DS `read`/`write`, `_co_`, `_nc_` and `_num_` added, ...).
fn candidate(name: &str) -> Option<String> {
    let name = name.strip_prefix("v_dual_").map_or(name.to_string(), |r| format!("v_{r}"));
    if let Some((_, to)) = RENAMED.iter().find(|(from, _)| *from == name) {
        return Some(to.to_string());
    }
    if let Some(rest) = name.strip_prefix("ds_") {
        let rest = [
            ("load_2addr_stride64_", "read2st64_"),
            ("store_2addr_stride64_", "write2st64_"),
            ("load_2addr_", "read2_"),
            ("store_2addr_", "write2_"),
            ("load_", "read_"),
            ("store_", "write_"),
            ("storexchg_2addr_stride64_rtn", "wrxchg2st64_rtn"),
            ("storexchg_2addr_rtn", "wrxchg2_rtn"),
            ("storexchg_rtn", "wrxchg_rtn"),
            ("cmpstore_", "cmpst_"),
        ]
        .iter()
        .find_map(|(from, to)| rest.strip_prefix(from).map(|r| format!("{to}{r}")))
        .unwrap_or_else(|| rest.to_string());
        return Some(format!("ds_{}", rest.replace("_num_", "_")));
    }
    for seg in ["global_", "flat_", "scratch_", "buffer_"] {
        let Some(rest) = name.strip_prefix(seg) else { continue };
        let what = if let Some(w) = rest.strip_prefix("load_") {
            let w = match w {
                "b32" => "dword",
                "b64" => "dwordx2",
                "b96" => "dwordx3",
                "b128" => "dwordx4",
                "u8" => "ubyte",
                "i8" => "sbyte",
                "u16" => "ushort",
                "i16" => "sshort",
                "d16_u8" => "ubyte_d16",
                "d16_i8" => "sbyte_d16",
                "d16_b16" => "short_d16",
                "d16_hi_u8" => "ubyte_d16_hi",
                "d16_hi_i8" => "sbyte_d16_hi",
                "d16_hi_b16" => "short_d16_hi",
                w => w,
            };
            format!("load_{w}")
        } else if let Some(w) = rest.strip_prefix("store_") {
            let w = match w {
                "b8" => "byte",
                "b16" => "short",
                "b32" => "dword",
                "b64" => "dwordx2",
                "b96" => "dwordx3",
                "b128" => "dwordx4",
                "d16_hi_b8" => "byte_d16_hi",
                "d16_hi_b16" => "short_d16_hi",
                w => w,
            };
            format!("store_{w}")
        } else {
            let (op, ty) = rest.strip_prefix("atomic_")?.rsplit_once('_')?;
            let op = match (op, &ty[..1]) {
                ("min" | "max", "i") => format!("s{op}"),
                ("min" | "max", "u") => format!("u{op}"),
                ("min_num" | "max_num", _) => op[..3].to_string(),
                _ => op.to_string(),
            };
            match ty {
                "u32" | "i32" | "b32" => format!("atomic_{op}"),
                "u64" | "i64" | "b64" => format!("atomic_{op}_x2"),
                _ => format!("atomic_{op}_{ty}"),
            }
        };
        return Some(format!("{seg}{what}"));
    }
    if let Some(rest) = name.strip_prefix("s_buffer_load_").or_else(|| name.strip_prefix("s_load_")) {
        let prefix = &name[..name.len() - rest.len()];
        let w = match rest {
            "b32" => "dword",
            "b64" => "dwordx2",
            "b128" => "dwordx4",
            "b256" => "dwordx8",
            "b512" => "dwordx16",
            _ => return None,
        };
        return Some(format!("{prefix}{w}"));
    }
    if name.starts_with("s_") {
        return Some(name.replace("_co_", "_").replace("_not1_", "n2_").replace("_not0_", "n1_"));
    }
    Some(name.replace("_nc_", "_").replace("_num_", "_"))
}

/// The GFX9 name of a GFX12 mnemonic, when the GFX9 translation knows it.
fn gfx9_name(name: &'static str) -> &'static str {
    if zlocm_isa::gfx9::mnemonic(name).is_some() {
        return name;
    }
    candidate(name)
        .and_then(|c| zlocm_isa::gfx9::mnemonic(&c).or_else(|| EXTRA.iter().copied().find(|e| *e == c)))
        .unwrap_or(name)
}

/// A decoded GFX12 instruction as the translation reads it: in GFX9 terms where GFX9 has the instruction, the null
/// register a zero source or a discarded destination.
pub fn lower(mut i: Inst) -> Inst {
    if let Some(y) = i.dual.take() {
        i.dual = Some(Box::new(lower(*y)));
    }
    let null = |o: Operand, dst: bool| match o {
        Operand::Special(NULL) if dst => Operand::S(DISCARD),
        Operand::Special(NULL) => Operand::Int(0),
        o => o,
    };
    i.dst = null(i.dst, true);
    i.sdst = null(i.sdst, true);
    i.src = i.src.map(|o| null(o, false));
    if i.name == "v_dual_bitop2_b32" {
        // v_bitop3_b32 with a zero third input, its truth table where gfx950 keeps it.
        i.name = "v_bitop3_b32";
        (i.mods.neg, i.mods.abs, i.mods.omod) = ((i.imm & 7) as u8, (i.imm >> 3 & 7) as u8, (i.imm >> 6 & 3) as u8);
        return i;
    }
    if i.name == "s_add_pc_i64" {
        // By a constant: a branch to the next instruction plus it, its offset in dwords where `target()` reads it.
        let by = match i.src[0] {
            Operand::Int(k) => Some(k as i64),
            Operand::Lit(x) => Some(x as i32 as i64),
            Operand::Lit64(x) => Some(x as i64),
            _ => None,
        };
        if let Some(by) = by {
            i.imm = ((i.len as i64 - 4 + by) >> 2) as i32;
        }
    }
    let renamed = gfx9_name(i.name);
    if i.name.starts_with("ds_cmpstore") && renamed != i.name {
        // GFX12 takes the new value in data0 and the comparand in data1, GFX9 the other way round.
        i.src.swap(1, 2);
    }
    i.name = renamed;
    i
}

/// Translates a lowered GFX12 instruction: X and Y of a dual-issue one, both reading before either writes (the
/// writes are made when the instruction is done).
pub fn inst(em: &mut Em, i: &Inst) -> Result<()> {
    if gfx9::scalar::msb_dynamic(em) && i.name != "s_set_vgpr_msb" {
        return gfx9::scalar::dynamic_msb(em, i, dual);
    }
    if em.vgpr_msb != 0 && i.name != "s_set_vgpr_msb" {
        let mut wide = high_vgprs(i, em.vgpr_msb);
        if let Some(y) = &i.dual {
            wide.dual = Some(Box::new(high_vgprs(y, em.vgpr_msb)));
        }
        return dual(em, &wide);
    }
    dual(em, i)
}

fn dual(em: &mut Em, i: &Inst) -> Result<()> {
    if let Some(y) = &i.dual {
        one(em, &Inst { dual: None, ..i.clone() })?;
        return one(em, y);
    }
    one(em, i)
}

/// `i` with the VGPR MSBs `msb` added to its VGPR numbers: src0, src1, src2 and the destination take fields 0 to 3
/// (as LLVM assigns them: DS addr, data0, data1, vdst; FLAT vaddr, vdata, vdst; buffer vaddr and vdata, which is
/// the destination here), except that `v_fmamk`'s second VGPR source takes field 2 (its K is field 1's operand).
pub(crate) fn high_vgprs(i: &Inst, msb: u8) -> Inst {
    let field = |f: usize| (msb >> (2 * f) & 3) as u16 * 256;
    let high = |o: Operand, f: usize| match o {
        Operand::V(n) => Operand::V(n + field(f)),
        o => o,
    };
    let mut w = Inst { dual: None, ..i.clone() };
    for k in 0..3 {
        let f = if k == 1 && i.name.contains("fmamk") { 2 } else { k };
        w.src[k] = high(i.src[k], f);
    }
    w.dst = high(i.dst, 3);
    w
}

/// Named barriers as LLVM's AMDGPU execution-synchronization model describes them: barrier `id` (1 to 16) has an
/// expected count of waves, set by `s_barrier_init` (M0: id in bits 4:0, count from bit 16) or by a signal whose
/// M0 gives a nonzero count (bits 22:16), and lowered by `s_barrier_leave` for the barrier the wave last joined.
/// A signal is PTX `barrier.sync id` over that many warps, so the wave waits there (its `s_barrier_wait` is then
/// a no-op); barrier 16, past PTX's 16 barriers (0 the workgroup's), is the wave counting itself in and waiting for
/// the last to move its generation (word `GENERATION`) on. Id 0 (the null barrier) and ids past 16 (named barriers
/// not allocated: "S_NOP behavior", CDNA 5 ISA 5.6.2) do nothing. Signalling a barrier whose expected count is 0
/// traps: the ISA calls a member count not above the signal count invalid ("may cause the barrier to not
/// complete"), a hang the trap reports instead. `zlocm_nbar` holds, per id, the expected count (word `id`) and the waves arrived in this phase (word
/// `NAMED + id`, the workgroup's for its `s_barrier_signal_isfirst` at `NAMED + 0`), then per wave the barrier it
/// joined (word `2 NAMED + wave`), then barrier 16's generation.
pub(crate) const NAMED: u32 = 17;
/// Barrier 16's generation in `zlocm_nbar`.
const GENERATION: u32 = 2 * NAMED + 32;
/// The words of `zlocm_nbar`: two per id, one per wave of a workgroup of 1,024 threads, the generation.
pub(crate) const NAMED_WORDS: u32 = GENERATION + 1;

/// Whether `i` uses the named barriers' state.
pub(crate) fn is_named_barrier(i: &Inst) -> bool {
    match i.name {
        "s_barrier_signal" => !matches!(i.src[0], Operand::Int(-1 | -3)),
        n => matches!(
            n,
            "s_barrier_signal_isfirst"
                | "s_barrier_init"
                | "s_barrier_join"
                | "s_barrier_leave"
                | "s_get_barrier_state"
        ),
    }
}

/// Zeroes `zlocm_nbar` at the kernel's start, before any wave can use it.
pub(crate) fn clear_named_barriers(em: &mut Em) {
    let (t, p) = (em.t(), em.p());
    let a = em.t();
    em.line(format!("mov.u32 {t}, %tid.x; setp.lt.u32 {p}, {t}, {NAMED_WORDS}; shl.b32 {t}, {t}, 2"));
    em.line(format!("mov.u32 {a}, zlocm_nbar; add.u32 {a}, {a}, {t}; @{p} st.shared.u32 [{a}], 0; bar.sync 0"));
}

/// `a` = the address of word `index` of `zlocm_nbar`, through `scratch`.
fn barrier_word(em: &mut Em, a: &str, scratch: &str, index: &str) {
    em.line(format!("mov.u32 {a}, zlocm_nbar; shl.b32 {scratch}, {index}, 2; add.u32 {a}, {a}, {scratch}"));
}

/// `w` = the waves of the workgroup, through `scratch`.
fn workgroup_waves(em: &mut Em, w: &str, scratch: &str) {
    em.line(format!("mov.u32 {w}, %ntid.y; mov.u32 {scratch}, %ntid.z; mul.lo.u32 {w}, {w}, {scratch}"));
    em.line(format!(
        "mov.u32 {scratch}, %ntid.x; mul.lo.u32 {w}, {w}, {scratch}; add.u32 {w}, {w}, 31; shr.u32 {w}, {w}, 5"
    ));
}

/// One lane counts the wave in at the shared word `word`, of `expected` waves a phase, and every lane gets the count
/// before (`old`): the first of a phase sees 0, the last (`expected` - 1, in `last`) wraps the count to 0.
fn count_in(em: &mut Em, [old, last, q]: [&str; 3], word: &str, expected: &str) {
    em.line(format!("mov.u32 {old}, 1; sub.u32 {last}, {expected}, 1; setp.eq.u32 {q}, %lane, 0"));
    em.line(format!("@{q} atom.shared.inc.u32 {old}, [{word}], {last}"));
    em.line(format!("shfl.sync.idx.b32 {old}, {old}, 0, 31, 0xffffffff"));
}

fn named_barrier(em: &mut Em, i: &Inst) -> Result<()> {
    // The barrier's id, and the count M0 gives (0 for none).
    let (id, n, skip, p) = (em.t(), em.t(), em.p(), em.p());
    let m0 = match i.src[0] {
        Operand::S(r) => Some(format!("%s{r}")),
        _ => None,
    };
    let reads_m0 = matches!(i.name, "s_barrier_init") || (i.name == "s_barrier_signal" && m0.is_some());
    match (i.src[0], &m0) {
        (Operand::Int(k), _) if i.name != "s_barrier_leave" => em.line(format!("mov.u32 {id}, {k}")),
        (_, Some(m0)) => em.line(format!("and.b32 {id}, {m0}, 31")),
        _ => em.line(format!("mov.u32 {id}, 0")),
    }
    if reads_m0 {
        em.line(format!("bfe.u32 {n}, %s{}, 16, 7", zlocm_isa::gfx9::M0));
    } else {
        em.line(format!("mov.u32 {n}, 0"));
    }
    let wave_word = format!("{}", 4 * 2 * NAMED);
    match i.name {
        "s_barrier_signal_isfirst" if matches!(i.src[0], Operand::Int(-1 | -3)) => {
            let (w, a) = (em.t(), em.t());
            workgroup_waves(em, &w, &a);
            em.line(format!("mov.u32 {a}, zlocm_nbar; add.u32 {a}, {a}, {}", 4 * NAMED));
            let (old, lim, q) = (em.t(), em.t(), em.p());
            count_in(em, [&old, &lim, &q], &a, &w);
            em.line(format!("setp.eq.u32 %scc, {old}, 0"));
            em.line("bar.sync 0");
        }
        "s_barrier_signal" | "s_barrier_signal_isfirst" => {
            let (e, a, c, old, g0, last) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.t());
            let (q16, ql) = (em.p(), em.p());
            let end = format!("ZNB{}", i.offset);
            // Ids past 16 (not allocated) act as S_NOP, as the null barrier does.
            em.line(format!("setp.eq.u32 {skip}, {id}, 0; setp.gt.u32 {p}, {id}, 16; or.pred {skip}, {skip}, {p}"));
            em.line(format!("setp.ne.u32 %scc, {id}, {id}; @{skip} bra.uni {end}"));
            barrier_word(em, &a, &c, &id);
            em.line(format!("setp.ne.u32 {p}, {n}, 0; @{p} st.shared.u32 [{a}], {n}; ld.shared.u32 {e}, [{a}]"));
            em.line(format!("setp.eq.u32 {p}, {e}, 0; @{p} trap"));
            // Barrier 16's generation, read before the wave counts itself in.
            em.line(format!("setp.eq.u32 {q16}, {id}, 16; mov.u32 {g0}, 0"));
            em.line(format!("@{q16} ld.volatile.shared.u32 {g0}, [zlocm_nbar+{}]", 4 * GENERATION));
            em.line(format!("shfl.sync.idx.b32 {g0}, {g0}, 0, 31, 0xffffffff; membar.cta"));
            count_in(em, [&old, &last, &ql], &format!("{a}+{}", 4 * NAMED), &e);
            if i.name == "s_barrier_signal_isfirst" {
                em.line(format!("setp.eq.u32 %scc, {old}, 0"));
            }
            em.line(format!("@!{q16} bra.uni ZNH{}", i.offset));
            // Barrier 16, which PTX has no barrier for: the last wave in moves the generation on; the others wait
            // to see it moved.
            em.line(format!("setp.eq.u32 {p}, {old}, {last}; add.u32 {last}, {g0}, 1"));
            em.line(format!("@{p} st.volatile.shared.u32 [zlocm_nbar+{}], {last}; @{p} bra.uni {end}", 4 * GENERATION));
            let _ = writeln!(em.body, "ZNW{}:", i.offset);
            em.line(format!("ld.volatile.shared.u32 {c}, [zlocm_nbar+{}]; setp.eq.u32 {p}, {c}, {g0}", 4 * GENERATION));
            em.line(format!("@{p} bra.uni ZNW{}; membar.cta; bra.uni {end}", i.offset));
            let _ = writeln!(em.body, "ZNH{}:", i.offset);
            em.line(format!("shl.b32 {e}, {e}, 5; barrier.sync {id}, {e}"));
            let _ = writeln!(em.body, "{end}:");
        }
        // { 0:5, named barriers / 4: 3, 0, waves arrived: 7, 0:5, expected: 7, 0:3, valid } (pantheonsim's reading of
        // the CDNA 5 ISA). The workgroup's barrier (-1) expects its waves and, as its signals here wait for all of
        // them, has none arrived; ids other than -1 and 1 to 16 are not valid.
        "s_get_barrier_state" => {
            let Operand::S(dst) = i.dst else { return unsupported("s_get_barrier_state destination") };
            let (a, c, e, got) = (em.t(), em.t(), em.t(), em.t());
            if let Operand::Int(-1) = i.src[0] {
                workgroup_waves(em, &e, &c);
                em.line(format!("shl.b32 {e}, {e}, 4; or.b32 %s{dst}, {e}, {}", 4 << 24 | 1));
            } else {
                em.line(format!("setp.eq.u32 {skip}, {id}, 0; setp.gt.u32 {p}, {id}, 16; or.pred {skip}, {skip}, {p}"));
                barrier_word(em, &a, &c, &id);
                em.line(format!("mov.u32 %s{dst}, {}", 4 << 24));
                em.line(format!(
                    "@!{skip} ld.volatile.shared.u32 {e}, [{a}]; @!{skip} ld.volatile.shared.u32 {got}, [{a}+{}]",
                    4 * NAMED
                ));
                em.line(format!("@!{skip} and.b32 {e}, {e}, 127; @!{skip} and.b32 {got}, {got}, 127"));
                em.line(format!("@!{skip} shl.b32 {e}, {e}, 4; @!{skip} shl.b32 {got}, {got}, 16"));
                em.line(format!("@!{skip} or.b32 {e}, {e}, {got}; @!{skip} or.b32 %s{dst}, {e}, {}", 4 << 24 | 1));
            }
        }
        "s_barrier_init" => {
            let a = em.t();
            em.line(format!("setp.eq.u32 {skip}, {id}, 0; setp.gt.u32 {p}, {id}, 16; or.pred {skip}, {skip}, {p}"));
            barrier_word(em, &a, &id, &id);
            em.line(format!("@!{skip} st.shared.u32 [{a}], {n}; @!{skip} st.shared.u32 [{a}+{}], 0", 4 * NAMED));
        }
        "s_barrier_join" => {
            // Id 0 joins none; ids past 16 are made 0 ("Joining a barrier other than 1-16 gets converted to barrier
            // 0").
            let a = em.t();
            barrier_word(em, &a, &n, "%wave");
            em.line(format!("setp.gt.u32 {p}, {id}, 16; @{p} mov.u32 {id}, 0; st.shared.u32 [{a}+{wave_word}], {id}"));
        }
        _ => {
            // s_barrier_leave: one lane takes the wave off the barrier it joined.
            let (a, b) = (em.t(), em.t());
            barrier_word(em, &a, &n, "%wave");
            em.line(format!("ld.shared.u32 {id}, [{a}+{wave_word}]; st.shared.u32 [{a}+{wave_word}], 0"));
            em.line(format!("setp.ne.u32 {p}, {id}, 0; setp.eq.and.u32 {p}, %lane, 0, {p}"));
            barrier_word(em, &b, &id, &id);
            em.line(format!("@{p} atom.shared.add.u32 {n}, [{b}], -1"));
        }
    }
    Ok(())
}

fn one(em: &mut Em, i: &Inst) -> Result<()> {
    if gfx9::gfx12_memory(em, i)? {
        return Ok(());
    }
    if let Some(allocated) = em.split_workgroup {
        if i.name == "s_barrier_wait" && i.imm as i16 == -1 {
            crate::cluster_named::workgroup_wait(em);
            return Ok(());
        }
        if i.name == "s_get_barrier_state" && i.src[0] == Operand::Int(-1) {
            return crate::cluster_named::state(em, i, allocated);
        }
        let first = crate::cluster_named::is_workgroup_first(i);
        if first || (i.name == "s_barrier_signal" && i.src[0] == Operand::Int(-1)) {
            crate::cluster_named::workgroup_signal(em, first);
            return Ok(());
        }
    }
    if let Some(allocated) = em.clustered_named
        && (is_named_barrier(i) || crate::cluster_named::is_wait(i))
    {
        return crate::cluster_named::inst(em, i, allocated);
    }
    match i.name {
        // Waits on counters, ALU dependency hints, clauses: PTX orders what they order.
        n if n.starts_with("s_wait_") => {}
        "s_barrier_wait" if em.cluster_blocks && i.imm as u16 == (-3i16) as u16 => crate::cluster::wait(em),
        "s_delay_alu" | "s_clause" | "s_barrier_wait" | "s_setprio_inc_wg" | "s_version" => {}
        "s_round_mode" | "s_denorm_mode" => gfx9::scalar::mode_imm(em, i)?,
        // Its bits 15:8 are the MSBs it replaces.
        "s_set_vgpr_msb" => gfx9::scalar::set_vgpr_msb(em, i.imm as u8),
        // Padding after the program's end.
        "s_code_end" => em.line("trap"),
        // A cluster occupies the CUDA block. Distinct named PTX barriers synchronize each logical workgroup.
        "s_barrier_signal" if i.src[0] == Operand::Int(-1) => em.workgroup_barrier(),
        "s_barrier_signal" if i.src[0] == Operand::Int(-3) => {
            if em.cluster_blocks {
                crate::cluster::arrive(em);
            } else if em.cluster.is_some() {
                em.line("bar.sync 0");
            }
        }
        // The named barriers, and isfirst of the workgroup's (`named_barrier`).
        "s_barrier_signal"
        | "s_barrier_signal_isfirst"
        | "s_barrier_init"
        | "s_barrier_join"
        | "s_barrier_leave"
        | "s_get_barrier_state" => named_barrier(em, i)?,
        "s_getreg_b32" if !matches!(gfx9::hwreg(i.imm).0, 1 | 18) => {
            let Operand::S(n) = i.dst else { return unsupported("s_getreg destination") };
            let (id, offset, _, field) = gfx9::hwreg(i.imm);
            if id == 28 && em.cluster.is_some() {
                // LLVM tests the cluster ID in bits 9:6. The logical workgroup ID is in bits 24:21.
                let state = em.t();
                em.line(format!(
                    "shl.b32 {state}, %cluster_wg, 21; or.b32 {state}, {state}, 64; and.b32 {state}, {state}, {field}; shr.u32 %s{n}, {state}, {offset}"
                ));
            } else {
                em.line(format!("mov.b32 %s{n}, 0"));
            }
        }
        "tensor_load_to_lds" | "tensor_store_from_lds" => tensor(em, i)?,
        "s_setreg_imm32_b32" | "s_setreg_b32" => setreg(em, i)?,
        // Prefetches into caches: nothing to do.
        "s_prefetch_inst" | "s_prefetch_inst_pc_rel" | "s_prefetch_data" | "s_prefetch_data_pc_rel" => {}
        n if n.starts_with("global_prefetch")
            || n.starts_with("flat_prefetch")
            || n.starts_with("s_buffer_prefetch") => {}
        "v_permlane16_b32" | "v_permlanex16_b32" => gfx9::permlane16(em, i)?,
        n if n.starts_with("v_cvt_scale_pk") => gfx9::cvt_scale_pk(em, i)?,
        n if n.starts_with("global_load_async_to_lds") || n.starts_with("global_store_async_from_lds") => {
            gfx9::async_lds(em, i)?
        }
        "global_inv" | "global_wb" | "global_wbinv" => {
            let scope = if i.mods.cache & 4 != 0 { "sys" } else { "gpu" };
            em.line(format!("fence.acq_rel.{scope}"));
        }
        "s_load_u8" | "s_load_i8" | "s_load_u16" | "s_load_i16" | "s_buffer_load_u8" | "s_buffer_load_i8"
        | "s_buffer_load_u16" | "s_buffer_load_i16" => {
            let Operand::S(n) = i.dst else { return unsupported("scalar memory data") };
            let ty = match &i.name[i.name.len() - 2..] {
                "u8" => "u8",
                "i8" => "s8",
                "16" if i.name.ends_with("u16") => "u16",
                _ => "s16",
            };
            let a = gfx9::smem_address(em, i)?;
            em.line(format!("ld.{ty} %s{n}, [{a}]"));
        }
        _ if i.format == Format::Vop3p && (i.name.starts_with("v_wmma") || i.name.starts_with("v_swmmac")) => {
            return gfx9::wmma(em, i);
        }
        _ => return gfx9::inst(em, i),
    }
    Ok(())
}

/// A hardware register write. MODE[19:12] are the VGPR MSBs (dst, src0, src1, src2: `s_set_vgpr_msb`'s fields
/// rotated by one), set here at translation time, so only from an immediate; register 26 (scheduling hints)
/// changes nothing translated; the rest is `gfx9::scalar::setreg`'s.
fn setreg(em: &mut Em, i: &Inst) -> Result<()> {
    let (id, offset, _, field) = gfx9::hwreg(i.imm);
    if id == 26 {
        return Ok(());
    }
    if id == 1 && field & 0xF_F000 != 0 {
        gfx9::scalar::vgpr_msb_write(em, i, offset, field)?;
    }
    gfx9::scalar::setreg(em, i)
}

/// The tensor data mover: a tile of up to five dimensions copied between global memory and LDS, as the
/// descriptor in the instruction's SGPR groups says (laid out as ROCm's `ck_tile::TDM_GROUP*` and aiter's
/// `opus::tdm_desc` build it). Group 0: count (0: nothing moves) in bits 1:0, gather mode bit 31 with 32-bit
/// indices if bit 30, LDS address, 57-bit global address. Group 1: element size 1 << bits 17:16, atomic-barrier
/// (18), iterate (19) and padding (20) enables, padding interval 2^(bits 24:22 + 1) dwords and amount bits 31:25 +
/// 1 dwords, the tensor's extent in dims 0 and 1 (from the tile's origin: elements past it are out of range), the
/// tile's extent in dims 0-2, and the strides (in elements) of dims 1 and 2; dim 0 is contiguous. Groups 2 and 3
/// (zero when absent): extents of dims 2-4, strides of dims 3 and 4, tile extents of dims 3 and 4, or in gather
/// mode the dim-1 indices (16 of 16 bits or 8 of 32 bits; the tile's dim-1 extent is how many are valid). The tile
/// is packed in LDS dim 0 first, padding added after each interval. Loads write 0 for elements out of range;
/// stores skip them. The wave's 32 threads copy it before the next instruction, so `s_wait_tensorcnt` has nothing
/// to wait for. With iterate_enable (not in gather mode) the copy repeats iterate_count + 1 times (group 2's tile
/// dim 3 field), the global and LDS addresses moving on by group 2's increments (in elements) each time (CDNA 5
/// ISA 10.11.3.1); with atomic_barrier_enable an LDS barrier arrive (`DS_ATOMIC_ASYNC_BARRIER_ARRIVE_B64`, 1)
/// follows at group 1's barrier address (10.11.3). In a cluster the descriptor mask selects the
/// requesting workgroups that receive a load. Stores use their local LDS regardless of the mask.
fn tensor(em: &mut Em, i: &Inst) -> Result<()> {
    let store = i.name == "tensor_store_from_lds";
    let (Operand::S(g0), Operand::S(g1)) = (i.src[0], i.src[1]) else {
        return unsupported("tensor descriptor operands");
    };
    let group = |o: Operand| match o {
        Operand::S(n) => Some(n as usize),
        _ => None,
    };
    let (g2, g3) = (group(i.src[2]), group(i.dst));
    let (g0, g1) = (g0 as usize, g1 as usize);
    let word = |g: Option<usize>, k: usize| g.map_or("0".to_string(), |g| format!("%s{}", g + k));
    let at = i.offset;
    let (done, top, next, complete) = (format!("TD{at}"), format!("TT{at}"), format!("TN{at}"), format!("TI{at}"));
    let p = em.p();
    em.line(format!("{{ .reg .b32 %c; and.b32 %c, %s{g0}, 3; setp.eq.u32 {p}, %c, 0; }} @{p} bra.uni {done}"));
    let space = if !store && em.cluster.is_some() {
        let receives = crate::cluster::receives_load(em, &format!("%s{g1}"));
        // A request can complete without delivering data to this workgroup.
        em.line(format!("@!{receives} bra.uni {complete}"));
        gfx9::cluster_load_space(i)
    } else {
        ".global".into()
    };
    let t = |em: &mut Em| em.t();
    let (size, lds, tile0, tile1, tile2, tile3, tile4) = (t(em), t(em), t(em), t(em), t(em), t(em), t(em));
    let (ext0, ext1, ext2, ext3, ext4, total, gather, wide) =
        (t(em), t(em), t(em), t(em), t(em), t(em), em.p(), em.p());
    let (base, s0, s1, s2, s3) = (em.d(), em.d(), em.d(), em.d(), em.d());
    em.line(format!("bfe.u32 {size}, %s{g1}, 16, 2; shl.b32 {size}, 1, {size}; mov.b32 {lds}, %s{}", g0 + 1));
    em.line(format!("{{ .reg .b32 %h; and.b32 %h, %s{}, 0x1FFFFFF; mov.b64 {base}, {{%s{}, %h}}; }}", g0 + 3, g0 + 2));
    em.line(format!("{{ .reg .b32 %c; and.b32 %c, %s{g0}, 0x80000000; setp.ne.u32 {gather}, %c, 0; }}"));
    em.line(format!("{{ .reg .b32 %c; and.b32 %c, %s{g0}, 0x40000000; setp.ne.u32 {wide}, %c, 0; }}"));
    // A 32-bit field from bit 16 of `a` on into `b`.
    let split = |em: &mut Em, d: &str, a: String, b: String| {
        em.line(format!("shf.r.clamp.b32 {d}, {a}, {b}, 16"));
    };
    split(em, &ext0, format!("%s{}", g1 + 1), format!("%s{}", g1 + 2));
    split(em, &ext1, format!("%s{}", g1 + 2), format!("%s{}", g1 + 3));
    em.line(format!(
        "shr.u32 {tile0}, %s{}, 16; and.b32 {tile1}, %s{}, 0xFFFF; shr.u32 {tile2}, %s{}, 16",
        g1 + 3,
        g1 + 4,
        g1 + 4
    ));
    em.line(format!("mov.b32 {ext2}, {}; mov.b32 {ext3}, {}", word(g2, 0), word(g2, 1)));
    em.line(format!("shr.u32 {tile3}, {}, 16", word(g2, 3)));
    let (lo, hi) = (word(g3, 1), word(g3, 2));
    em.line(format!("shf.r.clamp.b32 {ext4}, {lo}, {hi}, 16; shr.u32 {tile4}, {hi}, 16"));
    // 48-bit strides.
    let stride = |em: &mut Em, d: &str, lo: String, hi: String| {
        em.line(format!("{{ .reg .b32 %h; and.b32 %h, {hi}, 0xFFFF; mov.b64 {d}, {{{lo}, %h}}; }}"));
    };
    stride(em, &s0, format!("%s{}", g1 + 5), format!("%s{}", g1 + 6));
    em.line(format!(
        "{{ .reg .b32 %l, %h; shf.r.clamp.b32 %l, %s{}, %s{}, 16; shr.u32 %h, %s{}, 16; mov.b64 {s1}, {{%l, %h}}; }}",
        g1 + 6,
        g1 + 7,
        g1 + 7
    ));
    stride(em, &s2, word(g2, 2), word(g2, 3));
    stride(em, &s3, word(g3, 0), word(g3, 1));
    // Dims a tile does not use (extent 0) count once and are not range-checked. In gather mode only dims 0 and 1
    // are, dim 1 by the index.
    let (use2, use3, use4) = (em.p(), em.p(), em.p());
    em.line(format!("setp.ne.u32 {use2}, {tile2}, 0; setp.ne.u32 {use3}, {tile3}, 0; setp.ne.u32 {use4}, {tile4}, 0"));
    em.line(format!(
        "@{gather} setp.ne.u32 {use2}, 0, 0; @{gather} setp.ne.u32 {use3}, 0, 0; @{gather} setp.ne.u32 {use4}, 0, 0"
    ));
    // Iteration (not in gather mode): dim 3's fields are the LDS and global address increments and the count.
    let (iter, left, step) = (em.p(), t(em), em.d());
    em.line(format!("{{ .reg .b32 %c; and.b32 %c, %s{g1}, 0x80000; setp.ne.u32 {iter}, %c, 0; }}"));
    em.line(format!("@{gather} setp.ne.u32 {iter}, 0, 0; @{iter} setp.ne.u32 {use3}, 0, 0; mov.b32 {left}, 0"));
    em.line(format!("@{iter} mov.b32 {left}, {tile3}"));
    for (tile, u) in [(&tile2, &use2), (&tile3, &use3), (&tile4, &use4)] {
        em.line(format!("@!{u} mov.b32 {tile}, 1"));
    }
    em.line(format!("mul.lo.u32 {total}, {tile0}, {tile1}; mul.lo.u32 {total}, {total}, {tile2}"));
    em.line(format!("mul.lo.u32 {total}, {total}, {tile3}; mul.lo.u32 {total}, {total}, {tile4}"));
    // Padding: `every` bytes of data, then `pad` bytes.
    let (every, pad) = (t(em), t(em));
    em.line(format!("bfe.u32 {every}, %s{g1}, 22, 3; add.u32 {every}, {every}, 3; shl.b32 {every}, 1, {every}"));
    em.line(format!("bfe.u32 {pad}, %s{g1}, 25, 7; add.u32 {pad}, {pad}, 1; shl.b32 {pad}, {pad}, 2"));
    em.line(format!("{{ .reg .b32 %c; and.b32 %c, %s{g1}, 0x100000; setp.eq.u32 {p}, %c, 0; }} @{p} mov.b32 {pad}, 0"));
    let (e, r, x, row, inside, q) = (t(em), t(em), t(em), t(em), em.p(), em.p());
    let (off, wide_off, ga) = (em.d(), em.d(), em.d());
    em.line(format!("mov.b32 {e}, %lane"));
    let _ = writeln!(em.body, "{top}:");
    em.line(format!("setp.ge.u32 {q}, {e}, {total}; @{q} bra {next}"));
    // e -> (i0..i4); the element offset in global memory and whether it is in range.
    em.line(format!("rem.u32 {x}, {e}, {tile0}; div.u32 {r}, {e}, {tile0}; setp.lt.u32 {inside}, {x}, {ext0}"));
    em.line(format!("cvt.u64.u32 {off}, {x}"));
    em.line(format!("rem.u32 {row}, {r}, {tile1}; div.u32 {r}, {r}, {tile1}"));
    // Gather: dim 1's index from the list.
    let (idx, g16, g32) = (t(em), em.p(), em.p());
    em.line(format!("mov.b32 {idx}, {row}; and.pred {g32}, {gather}, {wide}; not.pred {g16}, {wide}"));
    em.line(format!("and.pred {g16}, {g16}, {gather}"));
    for k in 0..16u32 {
        let (src, bit) = if k < 8 {
            (word(g2, (k / 2) as usize), 16 * (k % 2))
        } else {
            (word(g3, ((k - 8) / 2) as usize), 16 * (k % 2))
        };
        em.line(format!(
            "{{ .reg .pred %m; .reg .b32 %v; setp.eq.and.u32 %m, {row}, {k}, {g16}; bfe.u32 %v, {src}, {bit}, 16; @%m mov.b32 {idx}, %v; }}"
        ));
    }
    for k in 0..8u32 {
        let src = if k < 4 { word(g2, k as usize) } else { word(g3, (k - 4) as usize) };
        em.line(format!("{{ .reg .pred %m; setp.eq.and.u32 %m, {row}, {k}, {g32}; @%m mov.b32 {idx}, {src}; }}"));
    }
    em.line(format!("{{ .reg .pred %m; setp.lt.u32 %m, {idx}, {ext1}; and.pred {inside}, {inside}, %m; }}"));
    em.line(format!("mul.wide.u32 {wide_off}, {idx}, 1; mad.lo.u64 {off}, {wide_off}, {s0}, {off}"));
    for (k, (tile, ext, s, u)) in
        [(&tile2, &ext2, &s1, &use2), (&tile3, &ext3, &s2, &use3), (&tile4, &ext4, &s3, &use4)].into_iter().enumerate()
    {
        if k < 2 {
            em.line(format!("rem.u32 {x}, {r}, {tile}; div.u32 {r}, {r}, {tile}"));
        } else {
            em.line(format!("mov.b32 {x}, {r}"));
        }
        em.line(format!("{{ .reg .pred %m; setp.lt.or.u32 %m, {x}, {ext}, !{u}; and.pred {inside}, {inside}, %m; }}"));
        em.line(format!("mul.wide.u32 {wide_off}, {x}, 1; mad.lo.u64 {off}, {wide_off}, {s}, {off}"));
    }
    em.line(format!(
        "cvt.u64.u32 {wide_off}, {size}; mul.lo.u64 {off}, {off}, {wide_off}; add.u64 {ga}, {base}, {off}"
    ));
    // The LDS address: packed, plus padding.
    let la = t(em);
    em.line(format!("mul.lo.u32 {la}, {e}, {size}"));
    em.line(format!(
        "{{ .reg .b32 %n; div.u32 %n, {la}, {every}; mad.lo.u32 {la}, %n, {pad}, {la}; }} add.u32 {la}, {la}, {lds}; add.u32 {la}, {la}, %ldsbase"
    ));
    let in_lds = em.p();
    em.line(format!("setp.lt.u32 {in_lds}, {la}, %ldsend"));
    let (sp, la) = em.lds_at(&la);
    for (bytes, ty) in [(1, "u8"), (2, "u16"), (4, "u32"), (8, "u64")] {
        let w = if bytes == 8 { "%w8" } else { "%w" };
        let decl = if bytes == 8 { ".reg .b64 %w8;" } else { ".reg .b32 %w;" };
        let zero = format!("mov.b{} {w}, 0", if bytes == 8 { 64 } else { 32 });
        if store {
            em.line(format!(
                "{{ .reg .pred %k, %g; {decl} setp.eq.u32 %k, {size}, {bytes}; and.pred %g, %k, {inside}; and.pred %g, %g, {in_lds}; @%g ld{sp}.{ty} {w}, [{la}]; @%g st.global.{ty} [{ga}], {w}; }}"
            ));
        } else {
            em.line(format!(
                "{{ .reg .pred %k, %g; {decl} setp.eq.u32 %k, {size}, {bytes}; {zero}; and.pred %g, %k, {inside}; @%g ld{space}.{ty} {w}, [{ga}]; and.pred %k, %k, {in_lds}; @%k st{sp}.{ty} [{la}], {w}; }}"
            ));
        }
    }
    em.line(format!("add.u32 {e}, {e}, 32; bra {top}"));
    let _ = writeln!(em.body, "{next}:");
    // The next iteration: the addresses moved on by the increments (in elements).
    em.line(format!("setp.ne.and.u32 {q}, {left}, 0, {iter}; @!{q} bra.uni {complete}"));
    em.line(format!("sub.u32 {left}, {left}, 1; mov.b32 {e}, %lane; cvt.u64.u32 {step}, {size}"));
    em.line(format!("mul.lo.u64 {step}, {step}, {s2}; add.u64 {base}, {base}, {step}"));
    em.line(format!("mad.lo.u32 {lds}, {ext3}, {size}, {lds}; bar.warp.sync -1; bra.uni {top}"));
    let _ = writeln!(em.body, "{complete}:");
    em.line("bar.warp.sync -1");
    // The atomic barrier: DS_ATOMIC_ASYNC_BARRIER_ARRIVE_B64 on the LDS barrier at group 1 bits 47:32 (x 8), once
    // the data has moved.
    let (ab, first) = (t(em), em.p());
    em.line(format!("{{ .reg .b32 %c; and.b32 %c, %s{g1}, 0x40000; setp.ne.u32 {first}, %c, 0; }}"));
    em.line(format!("setp.eq.and.u32 {first}, %lane, 0, {first}"));
    em.line(format!("and.b32 {ab}, %s{}, 0xFFFF; shl.b32 {ab}, {ab}, 3; add.u32 {ab}, {ab}, %ldsbase", g1 + 1));
    gfx9::lds_arrive(em, &format!("TB{at}"), &first, &ab);
    em.line("bar.warp.sync -1");
    let _ = writeln!(em.body, "{done}:");
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/gfx12.rs"]
mod tests;
