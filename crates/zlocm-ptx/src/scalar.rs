//! Scalar instructions beyond `gfx9.rs`'s own: lane-mask ALU (`s_wqm`, `s_quadmask`, `s_bitreplicate`), SGPR
//! indexing (`s_movrel*`), GFX12's 16-bit and IEEE scalar float, GCN's fork/join control stack, the hardware
//! registers (`s_setreg`, `s_getreg`), messages, scalar scratch and 64-bit wrapping atomics.
//!
//! MODE's rounding (bits 3:0) and denormal (7:4) fields apply to later float instructions as PTX can say it: `.rz`,
//! `.rm`, `.rp` for f32 and f64 operations and f32 to f16 conversions toward zero, `.ftz` for f32 (and f16)
//! operations where the field flushes both inputs and outputs (mode 0). The fields are known where every path to
//! an instruction sets them alike (`dataflow`, from the descriptor's initial MODE); elsewhere, the instruction is
//! made in each form that differs and the one MODE names at run time, kept in `%s128` by every write, runs.

use super::{Scc, Ty, call, hwreg, put_scalar, smem_address, src, src32};
use crate::{Em, Result, unsupported};
use std::collections::HashMap;
use std::fmt::Write;
use zlocm_isa::Family;
use zlocm_isa::gfx9::{EXEC, Format, Inst, M0, Operand};

/// MODE at run time, kept when the code writes it; TRAPSTS (GFX9) or EXCP_FLAG_USER (GFX12) likewise. Past the
/// SGPRs code can name, passed to functions as SGPRs are.
const MODE: &str = "%s128";
const TRAP: &str = "%s129";

/// The MODE bits whose value is followed through the code (`dataflow`): rounding and denormal modes, DX10 clamp,
/// IEEE and FP16_OVFL.
const TRACKED: u32 = 0x8003FF;

/// MODE.EXCP_EN (GFX9): invalid, input denormal, divide by zero, overflow, underflow, inexact, integer divide by
/// zero, as TRAPSTS.EXCP's bits 6:0.
const EXCP_EN: u32 = 0x7F000;

/// What the kernel's code does with the hardware registers, over all its functions.
pub(crate) struct Plan {
    family: Family,
    /// MODE at the start: rounding and denormal modes, DX10 clamp and IEEE (GFX9) and FP16_OVFL from
    /// COMPUTE_PGM_RSRC1.
    initial: u32,
    /// Whether any code writes MODE, so that it is kept at run time.
    writes_mode: bool,
    writes_trap: bool,
    /// Whether code sets the VGPR MSBs (GFX12) or MODE.GPR_IDX_EN (GFX9) from a register: then they are read at
    /// run time everywhere, whatever path led there.
    msb_reg: bool,
    idx_reg: bool,
    /// Whether float exceptions are detected (`exceptions`): GFX9 code that enables them (COMPUTE_PGM_RSRC2's
    /// EXCP_EN or a MODE write to bits 18:12) or reads TRAPSTS, whose flags accumulate whatever EXCP_EN says.
    excp: bool,
}

impl Plan {
    /// The plan of a kernel's code `insts`, from its descriptor's COMPUTE_PGM_RSRC1 `rsrc1`.
    pub(crate) fn new<'a>(insts: impl Iterator<Item = &'a Inst>, family: Family, rsrc1: u32, rsrc2: u32) -> Plan {
        let mut initial = (rsrc1 >> 12 & 0xFF) | (rsrc1 >> 26 & 1) << 23;
        if family == Family::Gfx9 {
            // EXCP_EN from COMPUTE_PGM_RSRC2 bits 30:24 (LLVM's `.amdhsa_exception_fp_ieee_*`).
            initial |= (rsrc1 >> 21 & 1) << 8 | (rsrc1 >> 23 & 1) << 9 | (rsrc2 >> 24 & 0x7F) << 12;
        }
        let (mut writes_mode, mut writes_trap, mut msb_reg, mut idx_reg) = (false, false, false, false);
        let mut excp = family == Family::Gfx9 && initial & EXCP_EN != 0;
        for i in insts {
            // Forks and joins keep the control stack pointer in MODE.CSP.
            writes_mode |= matches!(
                i.name,
                "s_round_mode" | "s_denorm_mode" | "s_cbranch_g_fork" | "s_cbranch_i_fork" | "s_cbranch_join"
            );
            if is_setreg(i) {
                let (id, _, _, field) = hwreg(i.imm);
                let from_register = i.name == "s_setreg_b32";
                writes_mode |= id == 1 && (field & !msb_bits(family) != 0 || from_register);
                writes_trap |= id == trap_id(family);
                msb_reg |= from_register && id == 1 && field & msb_bits(family) != 0;
                idx_reg |= from_register && id == 1 && family == Family::Gfx9 && field & 1 << 27 != 0;
                if family == Family::Gfx9 && id == 1 {
                    let (_, offset, _, _) = hwreg(i.imm);
                    excp |= match (i.name, i.src[0]) {
                        ("s_setreg_imm32_b32", Operand::Lit(x)) => x << offset & field & EXCP_EN != 0,
                        _ => field & EXCP_EN != 0,
                    };
                }
            }
            excp |= family == Family::Gfx9 && i.name == "s_getreg_b32" && hwreg(i.imm).0 == 3;
        }
        writes_trap |= excp;
        Plan { family, initial, writes_mode, writes_trap, msb_reg, idx_reg, excp }
    }
}

/// MODE's bits gfx1250 holds the VGPR MSBs in (`gfx12::setreg`).
fn msb_bits(family: Family) -> u32 {
    if family == Family::Gfx12 { 0xF_F000 } else { 0 }
}

/// The user-writable trap status register: TRAPSTS (3) on GFX9, EXCP_FLAG_USER (18) on GFX12.
fn trap_id(family: Family) -> u32 {
    if family == Family::Gfx12 { 18 } else { 3 }
}

fn is_setreg(i: &Inst) -> bool {
    matches!(i.name, "s_setreg_b32" | "s_setreg_imm32_b32")
}

/// The scalar translation's state in a function (`Em::scalar`).
#[derive(Default)]
pub(crate) struct State {
    family: Option<Family>,
    /// MODE is kept in `%s128`, TRAPSTS in `%s129`.
    mode_reg: bool,
    trap_reg: bool,
    /// MODE's `TRACKED` bits before each instruction, by address: (the bits known, their value).
    modes: HashMap<u32, (u32, u32)>,
    /// The bits of `Em::mode` known at the instruction being translated.
    known: u32,
    /// M0[15:12] (the operands GPR indexing applies to) while known.
    m0_mode: Option<u8>,
    /// Where an `s_cbranch_join` may go: each fork's two ways on.
    joins: Vec<u32>,
    /// GFX12's VGPR MSBs are read at run time (`dynamic_msb`), GPR indexing's state likewise (`indexed_operand`),
    /// in the whole unit.
    msb_dynamic: bool,
    idx_dynamic: bool,
    excp: bool,
}

/// Sets up the translation of a function's (or the kernel's, `kernel`) code `insts`: MODE in `%s128` at the
/// kernel's start, where MODE is known, the fork points as labels.
pub(crate) fn start(em: &mut Em, plan: &Plan, insts: &[Inst], kernel: bool) {
    let mut joins = Vec::new();
    for i in insts {
        match i.name {
            "s_cbranch_i_fork" => joins.extend([i.offset + i.len, i.target()]),
            "s_cbranch_g_fork" => joins.extend([i.offset + i.len].into_iter().chain(em.jumps.get(&i.offset).copied())),
            _ => {}
        }
    }
    joins.sort_unstable();
    joins.dedup();
    if insts.iter().any(|i| i.name == "s_cbranch_join") {
        em.targets.extend(joins.iter().copied());
    }
    em.mode = plan.initial;
    if kernel && plan.writes_mode {
        em.line(format!("mov.b32 {MODE}, {:#x}", plan.initial));
    }
    if kernel && plan.writes_trap {
        em.line(format!("mov.b32 {TRAP}, 0"));
    }
    em.scalar = State {
        family: Some(plan.family),
        mode_reg: plan.writes_mode,
        trap_reg: plan.writes_trap,
        known: TRACKED,
        m0_mode: kernel.then_some(0),
        joins,
        modes: HashMap::new(),
        msb_dynamic: plan.msb_reg,
        idx_dynamic: plan.idx_reg,
        excp: plan.excp,
    };
    if plan.msb_reg {
        // MODE[19:12] holds them (a kernel starts with 0, a function with its caller's).
        em.vgpr_msb = 0;
    }
    if plan.idx_reg {
        em.gpr_idx = Some(M0_MODE | EN_MODE);
    }
    if plan.writes_mode {
        // A function starts with its caller's MODE.
        let entry = if kernel { (TRACKED, plan.initial & TRACKED) } else { (0, 0) };
        em.scalar.modes = dataflow(em, insts, entry);
    }
}

/// A predicate (or, MODE known here, a constant "1" / "0") whether MODE has every bit of `bits` set to its value in
/// `value`.
pub(crate) fn mode_is(em: &mut Em, bits: u32, value: u32) -> String {
    if !em.scalar.mode_reg || em.scalar.known & bits == bits {
        return if em.mode & bits == value { "1" } else { "0" }.to_string();
    }
    let (t, p) = (em.t(), em.p());
    em.line(format!("and.b32 {t}, {MODE}, {bits:#x}; setp.eq.u32 {p}, {t}, {value:#x}"));
    p
}

/// Before instruction `i`: MODE as known there.
pub(crate) fn before(em: &mut Em, i: &Inst) {
    if em.scalar.mode_reg {
        let (known, value) = em.scalar.modes.get(&i.offset).copied().unwrap_or((0, 0));
        em.scalar.known = known;
        em.mode = (em.mode & !TRACKED) | (value & known);
    }
}

/// After instruction `i`, whose code starts at byte `start` of the body: a float instruction made to follow MODE.
pub(crate) fn after(em: &mut Em, i: &Inst, start: usize) {
    if em.scalar.idx_dynamic {
        em.gpr_idx = Some(M0_MODE | EN_MODE);
    }
    if i.dst == Operand::S(M0) && !i.name.starts_with("s_set_gpr_idx") && !is_setreg(i) {
        em.scalar.m0_mode = None;
        if let Some(m) = em.gpr_idx {
            em.gpr_idx = Some(m | M0_MODE);
        }
    }
    let checked = if em.scalar.excp { super::excp::checked(i) } else { None };
    if let Some(class) = class(i) {
        if em.scalar.excp && checked.is_none() {
            let text = em.body.split_off(start);
            let en = if em.scalar.mode_reg { None } else { Some(em.mode >> 12 & 0x7F) };
            em.body.push_str(&exceptions(&text, em.halves, en));
        }
        follow_mode(em, i, start, class);
    }
    if let Some(c) = checked {
        super::excp::wrap(em, i, start, c);
    }
}

/// Exception flags `f` (TRAPSTS.EXCP's bits) of the lanes of a thread's half: into TRAPSTS, and a trap where
/// MODE.EXCP_EN (known, or read at run time) enables one.
pub(super) fn raise(em: &mut Em, f: &str) {
    em.line(format!("or.b32 {TRAP}, {TRAP}, {f}"));
    let (e, q) = (em.t(), em.p());
    if em.scalar.mode_reg {
        em.line(format!("shr.u32 {e}, {MODE}, 12; and.b32 {e}, {e}, {f}"));
    } else {
        let en = em.mode >> 12 & 0x7F;
        if en == 0 {
            return;
        }
        em.line(format!("and.b32 {e}, {f}, {en:#x}"));
    }
    em.line(format!("setp.ne.u32 {q}, {e}, 0; @{q} trap"));
}

/// Instruction `i` of float `class`, whose code starts at byte `start` of the body, made to follow MODE.
fn follow_mode(em: &mut Em, i: &Inst, start: usize, class: Class) {
    let needed = class.mode_bits();
    if em.scalar.known & needed == needed || !em.scalar.mode_reg {
        let text = em.body.split_off(start);
        let mode = em.mode;
        em.body.push_str(&rewrite(&text, class, mode));
        return;
    }
    // MODE not known here: each form the instruction takes, chosen by MODE at run time.
    let text = em.body.split_off(start);
    let mut forms: Vec<(String, Vec<u32>)> = Vec::new();
    // Every value of the needed bits (the subsets of `needed`).
    let values = std::iter::successors(Some(0u32), |m| (*m != needed).then(|| m.wrapping_sub(needed) & needed));
    for m in values {
        let t = rewrite(&text, class, m);
        match forms.iter_mut().find(|f| f.0 == t) {
            Some(f) => f.1.push(m),
            None => forms.push((t, vec![m])),
        }
    }
    if forms.len() == 1 {
        em.body.push_str(&forms[0].0);
        return;
    }
    let (sel, p, at) = (em.t(), em.p(), i.offset);
    em.line(format!("and.b32 {sel}, {MODE}, {needed:#x}"));
    for (k, (_, modes)) in forms.iter().enumerate().skip(1) {
        for m in modes {
            em.line(format!("setp.eq.u32 {p}, {sel}, {m}; @{p} bra.uni ZM{at}_{k}"));
        }
    }
    for (k, (t, _)) in forms.iter().enumerate() {
        if k > 0 {
            let _ = writeln!(em.body, "ZM{at}_{k}:");
        }
        em.body.push_str(&relabel(t, &format!("_m{k}")));
        em.line(format!("bra.uni ZM{at}_E"));
    }
    let _ = writeln!(em.body, "ZM{at}_E:");
}

/// Branches beyond SOPP's: `s_cbranch_i_fork` (to `target()`) and `s_add_pc_i64` by a constant
/// (`gfx12::lower` puts its offset where `target()` reads it).
pub(crate) fn is_branch(i: &Inst) -> bool {
    i.name == "s_cbranch_i_fork" || (i.name == "s_add_pc_i64" && !matches!(i.src[0], Operand::S(_)))
}

/// Instructions after which the next in address order does not run.
fn stops(i: &Inst) -> bool {
    matches!(
        i.name,
        "s_endpgm" | "s_branch" | "s_setpc_b64" | "s_trap" | "s_rfe_b64" | "s_rfe_restore_b64" | "s_add_pc_i64"
    ) && !super::debugtrap(i)
        || i.name.starts_with("s_endpgm")
        || i.name == "s_code_end"
        || i.name == "v_illegal"
}

/// MODE's `TRACKED` bits before each of `insts` (from `entry` at the first), where every path there agrees on them:
/// (known bits, value). Calls may change them; code reached by computed jumps starts unknown.
fn dataflow(em: &Em, insts: &[Inst], entry: (u32, u32)) -> HashMap<u32, (u32, u32)> {
    let index: HashMap<u32, usize> = insts.iter().enumerate().map(|(k, i)| (i.offset, k)).collect();
    let mut state: Vec<Option<(u32, u32)>> = vec![None; insts.len()];
    let mut work = Vec::new();
    let merge = |state: &mut Vec<Option<(u32, u32)>>, work: &mut Vec<usize>, k: usize, s: (u32, u32)| {
        let new = match state[k] {
            None => s,
            Some((m, v)) => (m & s.0 & !(v ^ s.1), v & m & s.0 & !(v ^ s.1)),
        };
        if state[k] != Some(new) {
            state[k] = Some(new);
            work.push(k);
        }
    };
    if !insts.is_empty() {
        merge(&mut state, &mut work, 0, entry);
    }
    for t in &em.indirect {
        if let Some(&k) = index.get(t) {
            merge(&mut state, &mut work, k, (0, 0));
        }
    }
    while let Some(k) = work.pop() {
        let i = &insts[k];
        let (mut m, mut v) = state[k].unwrap();
        let mut set = |f: u32, val: Option<u32>| {
            let f = f & TRACKED;
            match val {
                Some(x) => (m, v) = (m | f, (v & !f) | (x & f)),
                None => (m, v) = (m & !f, v & !f),
            }
        };
        match i.name {
            "s_round_mode" => set(0xF, Some(i.imm as u32 & 0xF)),
            "s_denorm_mode" => set(0xF0, Some((i.imm as u32 & 0xF) << 4)),
            n if is_setreg(i) && hwreg(i.imm).0 == 1 => {
                let (_, offset, _, field) = hwreg(i.imm);
                match (n, i.src[0]) {
                    ("s_setreg_imm32_b32", Operand::Lit(x)) => set(field, Some(x << offset)),
                    _ => set(field, None),
                }
            }
            _ if em.calls.contains_key(&i.offset) => set(TRACKED, None),
            _ => {}
        }
        let s = (m, v);
        let mut next: Vec<u32> = Vec::new();
        if !stops(i) {
            next.push(i.offset + i.len);
        }
        if super::is_branch(i) {
            next.push(i.target());
        }
        next.extend(em.jumps.get(&i.offset).or(em.local_calls.get(&i.offset)));
        if i.name == "s_cbranch_join" {
            next.extend(&em.scalar.joins);
        }
        for t in next {
            if let Some(&j) = index.get(&t) {
                merge(&mut state, &mut work, j, s);
            }
        }
    }
    insts.iter().zip(state).filter_map(|(i, s)| s.map(|s| (i.offset, s))).collect()
}

// MODE in float instructions.

/// Which MODE fields a float instruction follows: f32's, or f64's and f16's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    F32,
    F64,
    F16,
}

impl Class {
    /// The MODE bits the instruction's PTX depends on: its rounding and denormal fields, FP16_OVFL for f16.
    fn mode_bits(self) -> u32 {
        match self {
            Class::F32 => 0x33,
            Class::F64 => 0xCC,
            Class::F16 => 0x8000CC,
        }
    }
}

/// The float type of a vector or scalar float instruction (its first float type: the result's), if MODE applies
/// to it. Not to matrix and dot products (round to nearest, as the ISA says of dot products), 8-, 6- and 4-bit
/// and bf16 conversions (their own rounding), round-toward-zero packing, nor the transcendental approximations,
/// whose accuracy is in ulps whatever the mode.
fn class(i: &Inst) -> Option<Class> {
    const NOT: &[&str] = &[
        "mfma", "smfmac", "wmma", "dot", "fp8", "bf8", "fp4", "fp6", "bf6", "scale", "bf16", "_exp", "_log", "_sin",
        "_cos", "_rcp", "_rsq", "_sqrt", "trig", "frexp", "ldexp", "mov", "cndmask", "lane", "pkrtz", "pk_rtz",
    ];
    let float = matches!(i.format, Format::Vop1 | Format::Vop2 | Format::Vop3 | Format::Vopc | Format::Vop3p)
        || (i.name.starts_with("s_") && matches!(i.format, Format::Sop1 | Format::Sop2 | Format::Sopc | Format::Sopk));
    if !float || NOT.iter().any(|n| i.name.contains(n)) {
        return None;
    }
    i.name.split('_').find_map(|t| match t {
        "f32" => Some(Class::F32),
        "f64" => Some(Class::F64),
        "f16" => Some(Class::F16),
        _ => None,
    })
}

/// PTX `text` of a `class` instruction as MODE (`mode`) has it: its round-to-nearest operations to the mode's
/// rounding where PTX has it, `.ftz` on its operations where the denormal mode flushes; with FP16_OVFL, f16 results
/// that overflowed clamped (`overflow16`).
fn rewrite(text: &str, class: Class, mode: u32) -> String {
    let round = match class {
        Class::F32 => mode & 3,
        _ => mode >> 2 & 3,
    } as usize;
    let ftz = match class {
        Class::F32 => mode >> 4 & 3 == 0,
        Class::F16 => mode >> 6 & 3 == 0,
        Class::F64 => false,
    };
    let partial = match class {
        Class::F32 => mode >> 4 & 3,
        _ => mode >> 6 & 3,
    } != 3
        && !ftz;
    let ovfl = class == Class::F16 && mode & 1 << 23 != 0;
    if round == 0 && !ftz && !partial && !(class == Class::F64 && mode >> 6 & 3 == 0) && !ovfl {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 64);
    for line in text.split_inclusive('\n') {
        if ovfl && let Some((open, line, srcs)) = overflow16(line) {
            // The statement, made as the mode says, between the checks of its sources and of its result.
            out.push_str(&open);
            out.push_str(&rewrite(&line, class, mode & !(1 << 23)));
            out.push_str(&srcs);
            continue;
        }
        // The operation: after a block's brace and a predicate.
        let mut at = line.len() - line.trim_start().len();
        if line[at..].starts_with('{') {
            at += 1;
            at += line[at..].len() - line[at..].trim_start().len();
        }
        if line[at..].starts_with('@') {
            at += line[at..].find(' ').map_or(0, |e| e + 1);
        }
        let end = line[at..].find([' ', ';', '\n']).map_or(line.len(), |e| at + e);
        if let Some(text) = emulate(line, at, end, class, mode) {
            out.push_str(&text);
            continue;
        }
        match operation(&line[at..end], class, round, ftz) {
            Some(op) => {
                out.push_str(&line[..at]);
                out.push_str(&op);
                out.push_str(&line[end..]);
            }
            None => out.push_str(line),
        }
    }
    out
}

/// The statement `line` (its operation from `at` to `end`) of a `class` instruction made in PTX where MODE (bits 7:0
/// of `mode`) asks what PTX has no modifier for: denormals flushed on input only or on output only (modes 2 and 1),
/// f64 denormals flushed, and f16 arithmetic rounded up, down or toward zero. Sources are flushed and the result
/// rounded and flushed by hand around the operation; f16's directed rounding comes from the exact result (f64, the
/// fma's rounded to odd) truncated to f16 and stepped away from zero when inexact in the mode's direction. None when
/// PTX's own operation (with `.ftz` and its rounding, `operation`) does.
fn emulate(line: &str, at: usize, end: usize, class: Class, mode: u32) -> Option<String> {
    let op = &line[at..end];
    let parts: Vec<&str> = op.split('.').collect();
    let (base, ty) = (parts[0], *parts.last()?);
    let want = match class {
        Class::F32 => "f32",
        Class::F64 => "f64",
        Class::F16 => "f16",
    };
    if ty != want || !matches!(base, "add" | "sub" | "mul" | "fma" | "mad" | "div" | "sqrt" | "rcp") {
        return None;
    }
    let (round, den) = match class {
        Class::F32 => (mode & 3, mode >> 4 & 3),
        _ => (mode >> 2 & 3, mode >> 6 & 3),
    };
    let directed16 = class == Class::F16 && round != 0 && matches!(base, "add" | "sub" | "mul" | "fma");
    let by_hand = den == 1 || den == 2 || class == Class::F64 && den == 0;
    if !directed16 && !by_hand {
        return None;
    }
    let (flush_in, flush_out) = (den == 0 || den == 2, den == 0 || den == 1);
    let pred = line[..at].trim().trim_start_matches('{').trim();
    let pred = pred.strip_prefix('@').map(|p| p.trim());
    let args: Vec<&str> = line[end..].trim().trim_end_matches(';').split(',').map(str::trim).collect();
    let (d, srcs) = args.split_first()?;
    let (b, exp, sign) = match ty {
        "f16" => ("b16", "0x7C00", "0x8000"),
        "f32" => ("b32", "0x7F800000", "0x80000000"),
        _ => ("b64", "0x7FF0000000000000", "0x8000000000000000"),
    };
    let u = format!("u{}", &b[1..]);
    let mut t = format!("\t{{ .reg .{b} %zs<4>, %zr, %zx, %zg; .reg .pred %zp;\n");
    let flush = |t: &mut String, x: &str, into: &str| {
        t.push_str(&format!(
            "\tand.{b} %zx, {x}, {exp};\n\tsetp.eq.{u} %zp, %zx, 0;\n\tand.{b} %zg, {x}, {sign};\n\
             \tselp.{b} {into}, %zg, {x}, %zp;\n"
        ));
    };
    let mut names = Vec::new();
    for (k, s) in srcs.iter().enumerate() {
        let n = format!("%zs{k}");
        if flush_in && s.starts_with('%') {
            flush(&mut t, s, &n);
        } else {
            t.push_str(&format!("\tmov.{b} {n}, {s};\n"));
        }
        names.push(n);
    }
    if directed16 {
        // Exact in f64 (sums and products of f16s), the fma to odd; then to odd at f32 precision, truncated to f16.
        t.push_str("\t{ .reg .f32 %za<3>, %zo, %zh; .reg .f64 %zd<3>, %zz, %zu, %zv; .reg .b64 %zw; .reg .b32 %zi; .reg .pred %zq, %zn;\n");
        for (k, n) in names.iter().enumerate() {
            t.push_str(&format!("\tcvt.f32.f16 %za{k}, {n};\n\tcvt.f64.f32 %zd{k}, %za{k};\n"));
        }
        let rest = (0..names.len()).map(|k| format!("%zd{k}")).collect::<Vec<_>>().join(", ");
        let f = if base == "mad" { "fma" } else { base };
        t.push_str(&format!(
            "\t{f}.rz.f64 %zz, {rest};\n\t{f}.rm.f64 %zu, {rest};\n\t{f}.rp.f64 %zv, {rest};\n\tsetp.ne.f64 %zq, %zu, %zv;\n\
             \tmov.b64 %zw, %zz;\n\t@%zq or.b64 %zw, %zw, 1;\n\tmov.b64 %zz, %zw;\n\
             \tcvt.rz.f32.f64 %zo, %zz;\n\tcvt.f64.f32 %zu, %zo;\n\tsetp.ne.f64 %zq, %zu, %zz;\n\
             \tmov.b32 %zi, %zo;\n\t@%zq or.b32 %zi, %zi, 1;\n\tmov.b32 %zo, %zi;\n\
             \tcvt.rz.f16.f32 %zr, %zo;\n\tcvt.f32.f16 %zh, %zr;\n\tsetp.neu.f32 %zq, %zh, %zo;\n\
             \tsetp.num.and.f32 %zq, %zo, %zo, %zq;\n"
        ));
        match round {
            1 => t.push_str("\tsetp.gt.and.f32 %zq, %zo, 0f00000000, %zq;\n"),
            2 => t.push_str("\tsetp.lt.and.f32 %zq, %zo, 0f00000000, %zq;\n"),
            _ => t.push_str("\tsetp.ne.and.f32 %zq, %zo, %zo, %zq;\n"),
        }
        t.push_str("\t@%zq add.u16 %zr, %zr, 1;\n\t}\n");
    } else {
        let mut p: Vec<&str> = parts.iter().copied().filter(|p| *p != "ftz").collect();
        if let Some(k) = p.iter().position(|p| *p == "rn") {
            p[k] = ["rn", "rp", "rm", "rz"][round as usize];
        }
        t.push_str(&format!("\t{} %zr, {};\n", p.join("."), names.join(", ")));
    }
    if flush_out {
        flush(&mut t, "%zr", "%zr");
    }
    match pred {
        Some(p) if !p.is_empty() => t.push_str(&format!("\t@{p} mov.{b} {d}, %zr;\n\t}}\n")),
        _ => t.push_str(&format!("\tmov.{b} {d}, %zr;\n\t}}\n")),
    }
    // A brace opening the line stays before the statement.
    Some(match line[..at].trim_start().starts_with('{') {
        true => format!("\t{{\n{t}"),
        false => t,
    })
}

/// MODE.FP16_OVFL on the PTX statement `line`, if it makes an f16 by arithmetic or conversion: "an overflowed FP16
/// result is clamped to +/- MAX_FP16, regardless of round mode, while still preserving true INF values" (CDNA 4
/// ISA, MODE). Returns the text before the statement (whether every source is finite), the statement alone and the
/// text after it (an infinite result of finite sources made 0x7BFF with its sign).
fn overflow16(line: &str) -> Option<(String, String, String)> {
    let mut at = line.len() - line.trim_start().len();
    let brace = line[at..].starts_with('{');
    if brace {
        at += 1;
        at += line[at..].len() - line[at..].trim_start().len();
    }
    let pred = line[at..].starts_with('@').then(|| {
        let e = line[at..].find(' ').map_or(line.len(), |e| at + e);
        let p = line[at + 1..e].to_string();
        at = e + 1;
        p
    });
    let end = line[at..].find([' ', ';', '\n']).map_or(line.len(), |e| at + e);
    let parts: Vec<&str> = line[at..end].split('.').collect();
    let (base, ty) = (parts[0], *parts.last()?);
    let arith = ty == "f16" && matches!(base, "add" | "sub" | "mul" | "fma" | "mad" | "div" | "sqrt" | "rcp");
    let convert = base == "cvt" && parts.len() >= 3 && parts[parts.len() - 2] == "f16" && matches!(ty, "f32" | "f64");
    if !arith && !convert {
        return None;
    }
    let args: Vec<&str> = line[end..].trim().trim_end_matches(';').split(',').map(str::trim).collect();
    let (d, srcs) = args.split_first()?;
    let (b, mag, inf) = match ty {
        "f16" => ("b16", "0x7FFF", "0x7C00"),
        "f32" => ("b32", "0x7FFFFFFF", "0x7F800000"),
        _ => ("b64", "0x7FFFFFFFFFFFFFFF", "0x7FF0000000000000"),
    };
    let u = format!("u{}", &b[1..]);
    let mut open = String::from(if brace { "\t{\n" } else { "" });
    open.push_str(&format!("\t{{ .reg .{b} %zf; .reg .b16 %zv; .reg .pred %zc, %zk;\n\tsetp.eq.u32 %zc, 0, 0;\n"));
    for s in srcs.iter().filter(|s| s.starts_with('%')) {
        open.push_str(&format!(
            "\tand.{b} %zf, {s}, {mag};\n\tsetp.ne.{u} %zk, %zf, {inf};\n\tand.pred %zc, %zc, %zk;\n"
        ));
    }
    if let Some(p) = &pred {
        open.push_str(&format!("\tand.pred %zc, %zc, {p};\n"));
    }
    let stmt = format!("\t{}{}", pred.map_or(String::new(), |p| format!("@{p} ")), &line[at..]);
    let close = format!(
        "\tand.b16 %zv, {d}, 0x7FFF;\n\tsetp.eq.and.u16 %zc, %zv, 0x7C00, %zc;\n\
         \t@%zc and.b16 %zv, {d}, 0x8000;\n\t@%zc or.b16 {d}, %zv, 0x7BFF;\n\t}}\n"
    );
    Some((open, stmt, close))
}

/// The float-format constants of a `bits`-wide float, as hex: the magnitude mask, the exponent field (infinity),
/// the quiet bit and the smallest normal.
fn format_bits(bits: u32) -> (&'static str, &'static str, &'static str, &'static str) {
    match bits {
        16 => ("0x7FFF", "0x7C00", "0x0200", "0x0400"),
        32 => ("0x7FFFFFFF", "0x7F800000", "0x00400000", "0x00800000"),
        _ => ("0x7FFFFFFFFFFFFFFF", "0x7FF0000000000000", "0x0008000000000000", "0x0010000000000000"),
    }
}

/// A float statement whose exceptions `exceptions` detects: its operation's parts, the destination and sources,
/// the source and result widths, and the text before the operation (indent, brace) and its predicate.
struct FloatOp<'a> {
    parts: Vec<&'a str>,
    d: &'a str,
    srcs: Vec<&'a str>,
    ws: u32,
    wd: u32,
    brace: bool,
    pred: Option<&'a str>,
    rest: &'a str,
}

fn float_op(line: &str) -> Option<FloatOp<'_>> {
    let mut at = line.len() - line.trim_start().len();
    let brace = line[at..].starts_with('{');
    if brace {
        at += 1;
        at += line[at..].len() - line[at..].trim_start().len();
    }
    let mut pred = None;
    if line[at..].starts_with('@') {
        let e = line[at..].find(' ').map(|e| at + e)?;
        pred = Some(&line[at + 1..e]);
        at = e + 1;
    }
    let end = line[at..].find([' ', ';', '\n']).map(|e| at + e)?;
    let parts: Vec<&str> = line[at..end].split('.').collect();
    let width = |t: &str| match t {
        "f16" => Some(16),
        "f32" => Some(32),
        "f64" => Some(64),
        _ => None,
    };
    let (ws, wd) = match parts[0] {
        "add" | "sub" | "mul" | "fma" | "mad" | "div" | "sqrt" | "rcp" => {
            let w = width(parts.last()?)?;
            parts.iter().any(|p| matches!(*p, "rn" | "rz" | "rm" | "rp")).then_some((w, w))?
        }
        "cvt" if parts.len() >= 3 => {
            let (wd, ws) = (width(parts[parts.len() - 2])?, width(parts[parts.len() - 1])?);
            (wd < ws).then_some((ws, wd))?
        }
        _ => return None,
    };
    let args: Vec<&str> = line[end..].trim().trim_end_matches(';').split(',').map(str::trim).collect();
    let (d, srcs) = args.split_first()?;
    Some(FloatOp { parts, d, srcs: srcs.to_vec(), ws, wd, brace, pred, rest: &line[at..] })
}

/// The float statements of instruction text `text` checked for IEEE exceptions as GFX9 reports them (CDNA 4 ISA
/// 3.10: TRAPSTS.EXCP, sticky, "accumulated regardless of the setting of EXCP_EN"; a trap where MODE.EXCP_EN
/// enables the exception, which ROCm's trap handler makes a fatal error of the dispatch): invalid (a NaN from
/// non-NaN sources, or a signaling NaN source), input denormal, divide by zero (a finite nonzero over zero), overflow
/// (an infinity from finite sources otherwise), inexact (the result rounded toward -infinity and toward +infinity
/// differ; for a conversion, the result widened back differs from the source; f16 arithmetic against f64) and
/// underflow (tiny and inexact). Flags count where the lane is active: a statement's half of a wave64 is the first
/// or second half of its statements (each half's code is made alike, in turn), else the last VGPR named. They go
/// into TRAPSTS (`%s129`); `en` is EXCP_EN where known (else read from MODE at run time).
fn exceptions(text: &str, halves: usize, en: Option<u32>) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let ops: Vec<usize> = (0..lines.len()).filter(|&k| float_op(lines[k]).is_some()).collect();
    if ops.is_empty() {
        return text.to_string();
    }
    // The half each statement computes for.
    let last_half = |k: usize| -> usize {
        for l in lines[..=k].iter().rev() {
            for (pos, _) in l.match_indices("%v").chain(l.match_indices("%ex")) {
                let rest = &l[pos..];
                let digits = rest.trim_start_matches("%ex").trim_start_matches("%v");
                if rest.starts_with("%ex") {
                    if let Some(h) = digits.chars().next().and_then(|c| c.to_digit(10)) {
                        return h as usize;
                    }
                } else if let Some((_, h)) = digits.split_once('_')
                    && let Some(h) = h.chars().next().and_then(|c| c.to_digit(10))
                {
                    return h as usize;
                }
            }
        }
        0
    };
    let half_of = |n: usize, k: usize| -> usize {
        if halves == 1 {
            0
        } else if ops.len().is_multiple_of(2) {
            usize::from(n >= ops.len() / 2)
        } else {
            last_half(k).min(halves - 1)
        }
    };
    let mut out = String::with_capacity(text.len() * 3);
    let mut n = 0;
    for (k, line) in lines.iter().enumerate() {
        let Some(op) = float_op(line).filter(|_| ops.contains(&k)) else {
            out.push_str(line);
            continue;
        };
        let h = half_of(n, k);
        n += 1;
        out.push_str(&check(&op, h, en));
    }
    out
}

/// One float statement `op` of half `h`, with the checks of `exceptions`.
fn check(op: &FloatOp, h: usize, en: Option<u32>) -> String {
    let (ws, wd) = (op.ws, op.wd);
    let base = op.parts[0];
    let mut t = String::from(if op.brace { "\t{\n" } else { "" });
    let _ = writeln!(
        t,
        "\t{{ .reg .b{ws} %xa<3>, %xt; .reg .b{wd} %xr, %xz, %xu, %xs; .reg .f64 %xd<4>; .reg .b32 %xf, %xe;"
    );
    t.push_str("\t.reg .pred %xn, %xi, %xs0, %xdn, %xq, %xp, %xy<3>, %xo<3>, %xrn, %xri, %xrt, %xx;\n");
    t.push_str("\tmov.b32 %xf, 0;\n\tsetp.ne.u32 %xn, 0, 0;\n\tsetp.ne.u32 %xi, 0, 0;\n");
    t.push_str("\tsetp.ne.u32 %xs0, 0, 0;\n\tsetp.ne.u32 %xdn, 0, 0;\n");
    let (mag, inf, quiet, min) = format_bits(ws);
    // Sources: saved (the statement may overwrite one) and classified.
    for (k, s) in op.srcs.iter().enumerate() {
        let _ = writeln!(t, "\tmov.b{ws} %xa{k}, {s};");
        let _ = write!(
            t,
            "\tand.b{ws} %xt, %xa{k}, {mag};\n\tsetp.gt.u{ws} %xq, %xt, {inf};\n\tor.pred %xn, %xn, %xq;\n\
             \tand.b{ws} %xt, %xa{k}, {quiet};\n\tsetp.eq.and.u{ws} %xq, %xt, 0, %xq;\n\tor.pred %xs0, %xs0, %xq;\n\
             \tand.b{ws} %xt, %xa{k}, {mag};\n\tsetp.eq.u{ws} %xq, %xt, {inf};\n\tor.pred %xi, %xi, %xq;\n\
             \tsetp.eq.u{ws} %xy{k}, %xt, 0;\n\tsetp.lt.u{ws} %xq, %xt, {min};\n\tsetp.ne.and.u{ws} %xq, %xt, 0, %xq;\n\
             \tor.pred %xdn, %xdn, %xq;\n\tsetp.lt.u{ws} %xo{k}, %xt, {inf};\n\tsetp.ne.and.u{ws} %xo{k}, %xt, 0, %xo{k};\n"
        );
    }
    // The statement.
    let _ = writeln!(t, "\t{}{}", op.pred.map_or(String::new(), |p| format!("@{p} ")), op.rest.trim_end());
    let _ = writeln!(t, "\tmov.b{wd} %xr, {};", op.d);
    let (dmag, dinf, _, dmin) = format_bits(wd);
    let _ = write!(
        t,
        "\tand.b{wd} %xs, %xr, {dmag};\n\tsetp.gt.u{wd} %xrn, %xs, {dinf};\n\tsetp.eq.u{wd} %xri, %xs, {dinf};\n\
         \tsetp.lt.u{wd} %xrt, %xs, {dmin};\n"
    );
    // Inexact into %xx.
    let srcs: Vec<String> = (0..op.srcs.len()).map(|k| format!("%xa{k}")).collect();
    let fty = |w: u32| format!("f{w}");
    if base == "cvt" {
        let _ = writeln!(t, "\tcvt.{}.{} %xa2, %xr;\n\tsetp.neu.{} %xx, %xa2, %xa0;", fty(ws), fty(wd), fty(ws));
    } else if ws == 16 {
        // f16 arithmetic: against its value in f64 (exact but for an fma's sum).
        for k in 0..srcs.len() {
            let _ = writeln!(t, "\t{{ .reg .f32 %xh; cvt.f32.f16 %xh, %xa{k}; cvt.f64.f32 %xd{k}, %xh; }}");
        }
        let f = if base == "mad" { "fma" } else { base };
        let args: Vec<String> = (0..srcs.len()).map(|k| format!("%xd{k}")).collect();
        let _ = writeln!(
            t,
            "\t{f}.rn.f64 %xd3, {};\n\t{{ .reg .f32 %xh; cvt.f32.f16 %xh, %xr; cvt.f64.f32 %xd0, %xh; }}\n\tsetp.neu.f64 %xx, %xd0, %xd3;",
            args.join(", ")
        );
    } else {
        let with = |r: &str| {
            op.parts
                .iter()
                .map(|p| if matches!(*p, "rn" | "rz" | "rm" | "rp") { r } else { p })
                .collect::<Vec<_>>()
                .join(".")
        };
        let _ = writeln!(
            t,
            "\t{} %xz, {};\n\t{} %xu, {};\n\tsetp.neu.f{wd} %xx, %xz, %xu;",
            with("rm"),
            srcs.join(", "),
            with("rp"),
            srcs.join(", ")
        );
    }
    t.push_str("\tnot.pred %xq, %xrn;\n\tand.pred %xx, %xx, %xq;\n\tnot.pred %xq, %xn;\n\tand.pred %xx, %xx, %xq;\n");
    // Divide by zero: a finite nonzero dividend (1 for rcp) over zero.
    let div0 = match (base, op.srcs.len()) {
        ("div", 2) => "\tand.pred %xp, %xo0, %xy1;\n",
        ("rcp", 1) => "\tmov.pred %xp, %xy0;\n",
        _ => "\tsetp.ne.u32 %xp, 0, 0;\n",
    };
    t.push_str(div0);
    // Flags: invalid 1, input denormal 2, divide by zero 4, overflow 8, underflow 16, inexact 32.
    t.push_str(
        "\tnot.pred %xq, %xn;\n\tand.pred %xq, %xq, %xrn;\n\tor.pred %xq, %xq, %xs0;\n\t@%xq or.b32 %xf, %xf, 1;\n\
         \t@%xdn or.b32 %xf, %xf, 2;\n\t@%xp or.b32 %xf, %xf, 4;\n\
         \tnot.pred %xq, %xi;\n\tand.pred %xq, %xq, %xri;\n\tnot.pred %xy2, %xp;\n\tand.pred %xq, %xq, %xy2;\n\
         \t@%xq or.b32 %xf, %xf, 8;\n\tand.pred %xq, %xrt, %xx;\n\t@%xq or.b32 %xf, %xf, 16;\n\
         \t@%xx or.b32 %xf, %xf, 32;\n",
    );
    // Only where the lane is active (and the statement ran).
    let _ = writeln!(t, "\t@!%ex{h} mov.b32 %xf, 0;");
    if let Some(p) = op.pred {
        let _ = writeln!(t, "\t@!{p} mov.b32 %xf, 0;");
    }
    let _ = writeln!(t, "\tor.b32 {TRAP}, {TRAP}, %xf;");
    match en {
        Some(0) => {}
        Some(e) => {
            let _ = writeln!(t, "\tand.b32 %xe, %xf, {e:#x};\n\tsetp.ne.u32 %xq, %xe, 0;\n\t@%xq trap;");
        }
        None => {
            let _ = writeln!(
                t,
                "\tshr.u32 %xe, {MODE}, 12;\n\tand.b32 %xe, %xe, %xf;\n\tsetp.ne.u32 %xq, %xe, 0;\n\t@%xq trap;"
            );
        }
    }
    t.push_str("\t}\n");
    t
}

fn is_type(p: &str) -> bool {
    matches!(p.as_bytes().first(), Some(b's' | b'u' | b'b' | b'f'))
        && p.len() >= 2
        && p[1..].starts_with(|c: char| c.is_ascii_digit())
}

/// The PTX operation `op` with AMD rounding mode `round` (0 nearest even, 1 up, 2 down, 3 toward zero) and
/// `ftz`, for an instruction of `class`; None when it stays as it is.
fn operation(op: &str, class: Class, round: usize, ftz: bool) -> Option<String> {
    let mut parts: Vec<&str> = op.split('.').collect();
    let base = parts[0];
    if parts.len() < 2
        || !matches!(
            base,
            "add" | "sub" | "mul" | "fma" | "mad" | "div" | "sqrt" | "rcp" | "rsqrt" | "min" | "max" | "setp" | "cvt"
        )
    {
        return None;
    }
    let types: Vec<&str> = parts.iter().copied().filter(|p| is_type(p)).collect();
    let (dst, src) = (types.first().copied().unwrap_or(""), types.last().copied().unwrap_or(""));
    let mut changed = false;
    if round != 0
        && let Some(k) = parts.iter().position(|p| *p == "rn")
    {
        // f16 arithmetic rounds to nearest only, a conversion to f16 to nearest or toward zero.
        let can = match dst {
            "f32" | "f64" => base != "min" && base != "max" && base != "setp",
            "f16" => base == "cvt" && round == 3,
            _ => false,
        };
        if can {
            parts[k] = ["rn", "rp", "rm", "rz"][round];
            changed = true;
        }
    }
    // Arithmetic flushes; compares, minimum and maximum are left as PTX has them (best reading: the ISA states the
    // denormal mode of arithmetic, not of these).
    let arithmetic = !matches!(base, "min" | "max" | "setp");
    let flushes = arithmetic
        && match class {
            Class::F32 if base == "cvt" => src.starts_with('f') && (dst == "f32" || src == "f32"),
            Class::F32 => dst == "f32",
            Class::F16 => base != "cvt" && (dst == "f16" || dst == "f16x2"),
            Class::F64 => false,
        };
    if ftz && flushes && !parts.contains(&"ftz") {
        let at = parts
            .iter()
            .position(|p| is_type(p) || matches!(*p, "sat" | "NaN" | "xorsign" | "relu" | "satfinite"))
            .unwrap_or(parts.len());
        parts.insert(at, "ftz");
        changed = true;
    }
    changed.then(|| parts.join("."))
}

/// `text` with the labels it defines given `suffix`, so that it can appear more than once in a function.
fn relabel(text: &str, suffix: &str) -> String {
    let labels: Vec<&str> = text.lines().filter_map(|l| l.trim().strip_suffix(':')).collect();
    let mut out = text.to_string();
    for l in labels {
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(k) = rest.find(l) {
            let before = rest[..k].chars().last();
            let after = rest[k + l.len()..].chars().next();
            let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            next.push_str(&rest[..k + l.len()]);
            if !word(before) && !word(after) {
                next.push_str(suffix);
            }
            rest = &rest[k + l.len()..];
        }
        next.push_str(rest);
        out = next;
    }
    out
}

// Scalar ALU.

/// Template rows (as `gfx9::SALU`'s) of scalar instructions `gfx9::salu` makes from a template. A 16-bit float
/// result is written zero-extended: the SALU writes whole SGPRs (the ISA's pseudocode writes D0.f16 only).
#[rustfmt::skip]
pub(super) const SALU: &[(&str, &str, Scc, &str)] = &[
    // Bit i of D is set iff the quad (4 bits) of S0 holding bit i has one set.
    ("s_wqm_b32", "b32 -> b32", Scc::NonZero, "shr.b32 $e, $0, 1; or.b32 $e, $e, $0; shr.b32 $f, $e, 2; or.b32 $e, $e, $f; and.b32 $e, $e, 0x11111111; mul.lo.u32 $d, $e, 15"),
    ("s_wqm_b64", "b64 -> b64", Scc::NonZero, "shr.b64 $E, $0, 1; or.b64 $E, $E, $0; shr.b64 $F, $E, 2; or.b64 $E, $E, $F; and.b64 $E, $E, 0x1111111111111111; mul.lo.u64 $d, $E, 15"),
    // Bit i of D is set iff quad i of S0 has a bit set: the quads' bits gathered.
    ("s_quadmask_b32", "b32 -> b32", Scc::NonZero, "shr.b32 $e, $0, 1; or.b32 $e, $e, $0; shr.b32 $f, $e, 2; or.b32 $e, $e, $f; and.b32 $e, $e, 0x11111111; shr.b32 $f, $e, 3; or.b32 $e, $e, $f; and.b32 $e, $e, 0x03030303; shr.b32 $f, $e, 6; or.b32 $e, $e, $f; and.b32 $e, $e, 0x000F000F; shr.b32 $f, $e, 12; or.b32 $e, $e, $f; and.b32 $d, $e, 0xFF"),
    ("s_quadmask_b64", "b64 -> b64", Scc::NonZero, "shr.b64 $E, $0, 1; or.b64 $E, $E, $0; shr.b64 $F, $E, 2; or.b64 $E, $E, $F; and.b64 $E, $E, 0x1111111111111111; shr.b64 $F, $E, 3; or.b64 $E, $E, $F; and.b64 $E, $E, 0x0303030303030303; shr.b64 $F, $E, 6; or.b64 $E, $E, $F; and.b64 $E, $E, 0x000F000F000F000F; shr.b64 $F, $E, 12; or.b64 $E, $E, $F; and.b64 $E, $E, 0x000000FF000000FF; shr.b64 $F, $E, 24; or.b64 $E, $E, $F; and.b64 $d, $E, 0xFFFF"),
    // Bits 2i and 2i + 1 of D are bit i of S0: the bits spread apart, then doubled.
    ("s_bitreplicate_b64_b32", "u32 -> b64", Scc::Keep, "cvt.u64.u32 $E, $0; shl.b64 $F, $E, 16; or.b64 $E, $E, $F; and.b64 $E, $E, 0x0000FFFF0000FFFF; shl.b64 $F, $E, 8; or.b64 $E, $E, $F; and.b64 $E, $E, 0x00FF00FF00FF00FF; shl.b64 $F, $E, 4; or.b64 $E, $E, $F; and.b64 $E, $E, 0x0F0F0F0F0F0F0F0F; shl.b64 $F, $E, 2; or.b64 $E, $E, $F; and.b64 $E, $E, 0x3333333333333333; shl.b64 $F, $E, 1; or.b64 $E, $E, $F; and.b64 $E, $E, 0x5555555555555555; shl.b64 $F, $E, 1; or.b64 $d, $E, $F"),
    ("s_pack_hl_b32_b16", "b32 b32 -> b32", Scc::Keep, "prmt.b32 $d, $0, $1, 0x5432"),
    // GFX12 16-bit scalar float.
    ("s_add_f16", "f16 f16 -> b32", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; add.rn.f16 %a, %a, %b; cvt.u32.u16 $d, %a; }"),
    ("s_sub_f16", "f16 f16 -> b32", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; sub.rn.f16 %a, %a, %b; cvt.u32.u16 $d, %a; }"),
    ("s_mul_f16", "f16 f16 -> b32", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; mul.rn.f16 %a, %a, %b; cvt.u32.u16 $d, %a; }"),
    ("s_fmac_f16", "f16 f16 -> b32", Scc::Keep, "{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; cvt.u16.u32 %c, $D; fma.rn.f16 %a, %a, %b, %c; cvt.u32.u16 $d, %a; }"),
    ("s_cvt_f16_f32", "f32 -> b32", Scc::Keep, "{ .reg .b16 %h; cvt.rn.f16.f32 %h, $0; cvt.u32.u16 $d, %h; }"),
    ("s_cvt_f32_f16", "f16 -> f32", Scc::Keep, "{ .reg .b16 %l, %h; mov.b32 {%l, %h}, $0; cvt.f32.f16 $d, %l; }"),
    ("s_cvt_hi_f32_f16", "b32 -> f32", Scc::Keep, "{ .reg .b16 %l, %h; mov.b32 {%l, %h}, $0; cvt.f32.f16 $d, %h; }"),
    ("s_cvt_pk_rtz_f16_f32", "f32 f32 -> b32", Scc::Keep, "{ .reg .b16 %l, %h; cvt.rz.f16.f32 %l, $0; cvt.rz.f16.f32 %h, $1; mov.b32 $d, {%l, %h}; }"),
    ("s_ceil_f16", "f16 -> b32", Scc::Keep, "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rpi.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("s_floor_f16", "f16 -> b32", Scc::Keep, "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rmi.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("s_trunc_f16", "f16 -> b32", Scc::Keep, "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rzi.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("s_rndne_f16", "f16 -> b32", Scc::Keep, "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rni.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    // Compares: lg is ordered, the n forms are true when unordered.
    ("s_cmp_o_f32", "f32 f32 ->", Scc::Keep, "setp.num.f32 %scc, $0, $1"),
    ("s_cmp_u_f32", "f32 f32 ->", Scc::Keep, "setp.nan.f32 %scc, $0, $1"),
    ("s_cmp_nge_f32", "f32 f32 ->", Scc::Keep, "setp.ltu.f32 %scc, $0, $1"),
    ("s_cmp_nlg_f32", "f32 f32 ->", Scc::Keep, "setp.equ.f32 %scc, $0, $1"),
    ("s_cmp_ngt_f32", "f32 f32 ->", Scc::Keep, "setp.leu.f32 %scc, $0, $1"),
    ("s_cmp_nle_f32", "f32 f32 ->", Scc::Keep, "setp.gtu.f32 %scc, $0, $1"),
    ("s_cmp_nlt_f32", "f32 f32 ->", Scc::Keep, "setp.geu.f32 %scc, $0, $1"),
    ("s_cmp_lt_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.lt.f16 %scc, %a, %b; }"),
    ("s_cmp_eq_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.eq.f16 %scc, %a, %b; }"),
    ("s_cmp_le_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.le.f16 %scc, %a, %b; }"),
    ("s_cmp_gt_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.gt.f16 %scc, %a, %b; }"),
    ("s_cmp_lg_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.ne.f16 %scc, %a, %b; }"),
    ("s_cmp_ge_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.ge.f16 %scc, %a, %b; }"),
    ("s_cmp_o_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.num.f16 %scc, %a, %b; }"),
    ("s_cmp_u_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.nan.f16 %scc, %a, %b; }"),
    ("s_cmp_nge_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.ltu.f16 %scc, %a, %b; }"),
    ("s_cmp_nlg_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.equ.f16 %scc, %a, %b; }"),
    ("s_cmp_ngt_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.leu.f16 %scc, %a, %b; }"),
    ("s_cmp_nle_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.gtu.f16 %scc, %a, %b; }"),
    ("s_cmp_neq_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.neu.f16 %scc, %a, %b; }"),
    ("s_cmp_nlt_f16", "f16 f16 ->", Scc::Keep, "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; setp.geu.f16 %scc, %a, %b; }"),
];

/// The scalar ALU instructions with code of their own here; None for others.
pub(super) fn salu(em: &mut Em, i: &Inst) -> Option<Result<()>> {
    Some(match i.name {
        "s_min_num_f16" | "s_max_num_f16" | "s_minimum_f16" | "s_maximum_f16" | "s_minimum_f32" | "s_maximum_f32" => {
            min_max(em, i)
        }
        "s_movrels_b32" | "s_movrels_b64" | "s_movreld_b32" | "s_movreld_b64" | "s_movrelsd_2_b32" => movrel(em, i),
        // M0[7:0] = S0[7:0].
        "s_set_gpr_idx_idx" => src32(em, i.src[0], 0, Ty::B32).map(|s| {
            em.line(format!("bfi.b32 %s{M0}, {s}, %s{M0}, 0, 8"));
        }),
        "s_cbranch_g_fork" | "s_cbranch_i_fork" => fork(em, i),
        // MODE.GPR_IDX_EN on; the rest is `gfx9::salu`'s.
        "s_set_gpr_idx_on" => {
            if em.scalar.mode_reg {
                em.line(format!("or.b32 {MODE}, {MODE}, {:#x}", 1u32 << 27));
            }
            return None;
        }
        "s_cbranch_join" => join(em, i),
        // Outside a trap handler (PRIV already 0), a jump to S0.
        "s_rfe_b64" | "s_rfe_restore_b64" if matches!(i.src[0], Operand::S(_)) => {
            call(em, &Inst { name: "s_setpc_b64", ..i.clone() })
        }
        // To a constant address, which is not in the code object: the wave faults, here a trap.
        "s_rfe_b64" | "s_rfe_restore_b64" => {
            em.line("trap");
            Ok(())
        }
        "s_add_pc_i64" => add_pc(em, i),
        // A 64-bit count of shader clocks.
        "s_get_shader_cycles_u64" => {
            let d = em.d();
            em.line(format!("mov.u64 {d}, %clock64"));
            put_scalar(em, i.dst, &d, Ty::B64)
        }
        "s_sendmsg_rtn_b32" | "s_sendmsg_rtn_b64" => message(em, i),
        // Every VGPR the code may name is there: a reallocation always succeeds.
        "s_alloc_vgpr" => {
            em.line("setp.eq.u32 %scc, 0, 0");
            Ok(())
        }
        "s_sleep_var" => Ok(()),
        "s_getreg_b32" => return getreg(em, i),
        "s_setreg_b32" | "s_setreg_imm32_b32" => setreg(em, i),
        _ => return None,
    })
}

/// `s_min_num` / `s_max_num` (IEEE minNum: a NaN loses; of two, the first quieted) and `s_minimum` /
/// `s_maximum` (IEEE minimum: a signaling NaN, quieted, before a quiet one, the first before the second), both
/// with -0 below +0, as the ISA's pseudocode orders the cases.
fn min_max(em: &mut Em, i: &Inst) -> Result<()> {
    let half = i.name.ends_with("f16");
    let (min, ieee) = (i.name.contains("min"), i.name.contains("imum"));
    let ty = if half { Ty::F16 } else { Ty::F32 };
    let (a0, b0) = (src32(em, i.src[0], 0, ty)?, src32(em, i.src[1], 0, ty)?);
    let (a, b, x, y, r) = (em.t(), em.t(), em.t(), em.t(), em.t());
    let (na, nb, l, z, q) = (em.p(), em.p(), em.p(), em.p(), em.p());
    let (sign, quiet) = if half { (0x8000u32, 0x200u32) } else { (0x8000_0000, 0x40_0000) };
    if half {
        em.line(format!("and.b32 {a}, {a0}, 0xFFFF; and.b32 {b}, {b0}, 0xFFFF"));
        em.line(format!("{{ .reg .b16 %h; cvt.u16.u32 %h, {a}; cvt.f32.f16 {x}, %h; }}"));
        em.line(format!("{{ .reg .b16 %h; cvt.u16.u32 %h, {b}; cvt.f32.f16 {y}, %h; }}"));
    } else {
        em.line(format!("mov.b32 {a}, {a0}; mov.b32 {b}, {b0}; mov.b32 {x}, {a}; mov.b32 {y}, {b}"));
    }
    em.line(format!("setp.nan.f32 {na}, {x}, {x}; setp.nan.f32 {nb}, {y}, {y}"));
    // a before b: a below (above) b, or -0 and +0 (+0 and -0).
    let (first, second) = if min { (sign, 0) } else { (0, sign) };
    em.line(format!("setp.{}.f32 {l}, {x}, {y}", if min { "lt" } else { "gt" }));
    em.line(format!(
        "setp.eq.u32 {z}, {a}, {first:#x}; setp.eq.and.u32 {z}, {b}, {second:#x}, {z}; or.pred {l}, {l}, {z}"
    ));
    em.line(format!("selp.b32 {r}, {a}, {b}, {l}"));
    if ieee {
        let (sa, sb) = (em.p(), em.p());
        em.line(format!("and.b32 {x}, {a}, {quiet:#x}; setp.eq.and.u32 {sa}, {x}, 0, {na}"));
        em.line(format!("and.b32 {y}, {b}, {quiet:#x}; setp.eq.and.u32 {sb}, {y}, 0, {nb}"));
        em.line(format!("@{nb} mov.b32 {r}, {b}; @{na} mov.b32 {r}, {a}"));
        em.line(format!("@{sb} or.b32 {r}, {b}, {quiet:#x}; @{sa} or.b32 {r}, {a}, {quiet:#x}"));
    } else {
        em.line(format!("@{nb} mov.b32 {r}, {a}; @{na} mov.b32 {r}, {b}; and.pred {q}, {na}, {nb}"));
        em.line(format!("@{q} or.b32 {r}, {a}, {quiet:#x}"));
    }
    put_scalar(em, i.dst, &r, Ty::B32)
}

/// The SGPRs indexing reaches: s0-s101 on GFX9, s0-s105 on GFX12. A source past them reads SGPR 0 (and 1), a
/// destination past them is not written, as the ISA says of out-of-range SGPRs.
fn sgprs(em: &Em) -> u32 {
    if em.scalar.family == Some(Family::Gfx12) { 106 } else { 102 }
}

/// `s_movrels` (D = SGPR[S0 + M0]), `s_movreld` (SGPR[D + M0] = S0) and `s_movrelsd_2_b32` (SGPR[D + M0[25:16]]
/// = SGPR[S0 + M0[9:0]]), each register picked among those indexing reaches. An indexed source is its raw operand
/// code plus the index, as the ISA's pseudocode has it: a constant's code is past the SGPRs, so it reads SGPR 0;
/// `s_movreld`'s source is a value, constants included.
fn movrel(em: &mut Em, i: &Inst) -> Result<()> {
    let n = if i.name.ends_with("b64") { 2 } else { 1 };
    let Operand::S(d) = i.dst else { return unsupported("SGPR indexing destination") };
    let s = raw_code(i.src[0]);
    let (from, to) = match i.name {
        "s_movrelsd_2_b32" => {
            let (f, t) = (em.t(), em.t());
            em.line(format!("bfe.u32 {f}, %s{M0}, 0, 10; add.u32 {f}, {f}, {s}"));
            em.line(format!("bfe.u32 {t}, %s{M0}, 16, 10; add.u32 {t}, {t}, {d}"));
            (Some(f), Some(t))
        }
        n => {
            let k = em.t();
            em.line(format!("add.u32 {k}, %s{M0}, {}", if n.starts_with("s_movrels_") { s } else { d.into() }));
            if n.starts_with("s_movrels_") { (Some(k), None) } else { (None, Some(k)) }
        }
    };
    let limit = sgprs(em);
    let vals: Vec<String> = (0..n)
        .map(|w| {
            let v = em.t();
            match &from {
                Some(f) => {
                    let p = em.p();
                    em.line(format!("mov.b32 {v}, %s{w}"));
                    for r in 0..limit - w {
                        em.line(format!("setp.eq.u32 {p}, {f}, {r}; @{p} mov.b32 {v}, %s{}", r + w));
                    }
                }
                None => {
                    if let Operand::S(r) = i.src[0] {
                        em.line(format!("mov.b32 {v}, %s{}", r as u32 + w));
                    }
                }
            }
            v
        })
        .collect();
    if from.is_none() && !matches!(i.src[0], Operand::S(_)) {
        // A constant moved: its 32 or 64 bits.
        let ty = if n == 2 { Ty::B64 } else { Ty::B32 };
        let c = src(em, i.src[0], 0, ty)?;
        match n {
            2 => em.line(format!("mov.b64 {{{}, {}}}, {c}", vals[0], vals[1])),
            _ => em.line(format!("mov.b32 {}, {c}", vals[0])),
        }
    }
    match to {
        Some(t) => {
            let p = em.p();
            for (w, v) in vals.iter().enumerate() {
                for r in 0..limit - w as u32 {
                    em.line(format!("setp.eq.u32 {p}, {t}, {r}; @{p} mov.b32 %s{}, {v}", r + w as u32));
                }
            }
        }
        None => {
            for (w, v) in vals.iter().enumerate() {
                em.line(format!("mov.b32 %s{}, {v}", d as usize + w));
            }
        }
    }
    Ok(())
}

/// An SSRC0 operand's code as encoded (`s_sendmsg_rtn`'s message, `s_movrel*`'s raw source address).
fn raw_code(o: Operand) -> u32 {
    match o {
        Operand::S(n) => n as u32,
        Operand::Int(k) if k >= 0 => 128 + k as u32,
        Operand::Int(k) => (192 - k) as u32,
        Operand::Float(c) => c as u32,
        Operand::Special(c) => c as u32,
        Operand::Lit(_) | Operand::Lit64(_) => 255,
        _ => 0,
    }
}

/// `s_sendmsg_rtn`: GET_REALTIME (131) returns the 100 MHz constant clock, as `s_memrealtime` reads it; the
/// doorbell (128) and dispatch (129) ids are 0, as the dispatch-id and queue user SGPRs read here: zlocm has no
/// HSA queue whose doorbell or packet counter they would name; SE / AID ids (135) are 0; the trap handler's
/// addresses (130, 133, 134) are 0, the handler (whose traps abort the dispatch) being zlocm's own code; others
/// return 0.
fn message(em: &mut Em, i: &Inst) -> Result<()> {
    let d = em.d();
    if raw_code(i.src[0]) == 131 {
        em.line(format!("mov.u64 {d}, %globaltimer; div.u64 {d}, {d}, 10"));
    } else {
        em.line(format!("mov.u64 {d}, 0"));
    }
    if i.name.ends_with("b64") {
        return put_scalar(em, i.dst, &d, Ty::B64);
    }
    let t = em.t();
    em.line(format!("cvt.u32.u64 {t}, {d}"));
    put_scalar(em, i.dst, &t, Ty::B32)
}

/// `s_add_pc_i64`: a jump by a constant offset from the next instruction (a branch, `is_branch`), or by a register's
/// to one of the addresses the kernel's other jumps may go to; elsewhere it traps.
fn add_pc(em: &mut Em, i: &Inst) -> Result<()> {
    let Operand::S(r) = i.src[0] else {
        em.line(format!("bra.uni L{}", i.target()));
        return Ok(());
    };
    let (t, p) = (em.t(), em.p());
    em.line(format!("add.u32 {t}, %s{r}, {}", i.offset + i.len));
    for c in em.indirect.clone() {
        em.line(format!("setp.eq.u32 {p}, {t}, {c}; @{p} bra.uni L{c}"));
    }
    em.line("trap");
    Ok(())
}

// Fork and join (GFX9's control stack: MODE.CSP and 128-bit entries in SGPRs 4 CSP to 4 CSP + 3).

/// The address in code-object terms of `offset`, as a 64-bit PC value.
fn pc(em: &mut Em, offset: u32) -> String {
    let d = em.d();
    em.line(format!("add.u64 {d}, %codebase, {offset}"));
    d
}

/// `s_cbranch_i_fork` / `s_cbranch_g_fork`: of the active lanes, those whose mask bit is set go to the target,
/// the others on; when both have lanes, the fewer go first and the others' { PC, EXEC } is pushed.
fn fork(em: &mut Em, i: &Inst) -> Result<()> {
    let g = i.name == "s_cbranch_g_fork";
    let mask = if g { i.src[0] } else { i.dst };
    let m = src(em, mask, 0, Ty::B64)?;
    let at = i.offset;
    let (target, label) = if g {
        let t = em.d();
        match i.src[1] {
            Operand::S(r) => em.line(format!("mov.b64 {t}, {{%s{r}, %s{}}}", r + 1)),
            // A constant address: outside the code object, so a jump there traps (below).
            c => {
                let c = src(em, c, 0, Ty::B64)?;
                em.line(format!("mov.b64 {t}, {c}"));
            }
        }
        (t, em.jumps.get(&at).map_or(format!("ZF{at}_X"), |t| format!("L{t}")))
    } else {
        (pc(em, i.target()), format!("L{}", i.target()))
    };
    let next = pc(em, at + i.len);
    let (ex, pass, fail, t) = (em.d(), em.d(), em.d(), em.d());
    let (p, q, a, b) = (em.p(), em.p(), em.t(), em.t());
    em.line(format!("mov.b64 {ex}, {{%s{EXEC}, %s{}}}; and.b64 {pass}, {m}, {ex}", EXEC + 1));
    em.line(format!("not.b64 {t}, {m}; and.b64 {fail}, {t}, {ex}"));
    em.line(format!("setp.eq.b64 {p}, {pass}, {ex}; @{p} bra.uni {label}"));
    em.line(format!("setp.eq.b64 {p}, {fail}, {ex}; @{p} bra.uni ZF{at}_N"));
    // q: the failing lanes go first, the passing ones are pushed to go to the target.
    em.line(format!("popc.b64 {a}, {fail}; popc.b64 {b}, {pass}; setp.lt.u32 {q}, {a}, {b}"));
    let (run, keep, to) = (em.d(), em.d(), em.d());
    em.line(format!("selp.b64 {run}, {fail}, {pass}, {q}; selp.b64 {keep}, {pass}, {fail}, {q}"));
    em.line(format!("selp.b64 {to}, {target}, {next}, {q}"));
    let csp = em.t();
    em.line(format!("bfe.u32 {csp}, {MODE}, 29, 3"));
    let words = [em.t(), em.t(), em.t(), em.t()];
    em.line(format!("mov.b64 {{{}, {}}}, {keep}; mov.b64 {{{}, {}}}, {to}", words[0], words[1], words[2], words[3]));
    let hit = em.p();
    for k in 0..8u32 {
        em.line(format!("setp.eq.u32 {hit}, {csp}, {k}"));
        for (w, v) in words.iter().enumerate() {
            em.line(format!("@{hit} mov.b32 %s{}, {v}", 4 * k as usize + w));
        }
    }
    em.line(format!("add.u32 {csp}, {csp}, 1; bfi.b32 {MODE}, {csp}, {MODE}, 29, 3"));
    em.line(format!("mov.b64 {{%s{EXEC}, %s{}}}, {run}", EXEC + 1));
    em.refresh_exec();
    em.line(format!("@!{q} bra.uni {label}"));
    if g && !em.jumps.contains_key(&at) {
        // A target the translation does not know.
        em.line(format!("bra.uni ZF{at}_N"));
        let _ = writeln!(em.body, "ZF{at}_X:");
        em.line("trap");
    }
    let _ = writeln!(em.body, "ZF{at}_N:");
    Ok(())
}

/// `s_cbranch_join`: at the CSP S0 saved, on; else the entry popped: its EXEC, and a jump to its PC (one of the
/// unit's fork points, `State::joins`; any other traps).
fn join(em: &mut Em, i: &Inst) -> Result<()> {
    let saved = src32(em, i.src[0], 0, Ty::U32)?;
    let at = i.offset;
    let (csp, p) = (em.t(), em.p());
    em.line(format!("bfe.u32 {csp}, {MODE}, 29, 3; setp.eq.u32 {p}, {csp}, {saved}; @{p} bra.uni ZJ{at}"));
    em.line(format!("add.u32 {csp}, {csp}, 7; and.b32 {csp}, {csp}, 7; bfi.b32 {MODE}, {csp}, {MODE}, 29, 3"));
    let words = [em.t(), em.t(), em.t(), em.t()];
    let hit = em.p();
    for k in 0..8u32 {
        em.line(format!("setp.eq.u32 {hit}, {csp}, {k}"));
        for (w, v) in words.iter().enumerate() {
            em.line(format!("@{hit} mov.b32 {v}, %s{}", 4 * k as usize + w));
        }
    }
    em.line(format!("mov.b32 %s{EXEC}, {}; mov.b32 %s{}, {}", words[0], EXEC + 1, words[1]));
    em.refresh_exec();
    let (to, off) = (em.d(), em.t());
    em.line(format!(
        "mov.b64 {to}, {{{}, {}}}; sub.u64 {to}, {to}, %codebase; cvt.u32.u64 {off}, {to}",
        words[2], words[3]
    ));
    for c in em.scalar.joins.clone() {
        em.line(format!("setp.eq.u32 {p}, {off}, {c}; @{p} bra.uni L{c}"));
    }
    em.line("trap");
    let _ = writeln!(em.body, "ZJ{at}:");
    Ok(())
}

// Hardware registers.

/// `Em::gpr_idx` flags: the operands indexed are M0[15:12]'s at run time (`M0_MODE`), and indexing is on only if
/// MODE.GPR_IDX_EN is, kept in `%s128` (`EN_MODE`).
pub(crate) const M0_MODE: u8 = 0x80;
pub(crate) const EN_MODE: u8 = 0x40;

/// The index of a vector operand (mode bit `bit`: 1, 2, 4 sources 0-2, 8 the destination) under the GPR indexing
/// state `mode` with M0[7:0] `idx`: `idx` if indexing applies to it, else 0 (the register named).
pub(crate) fn indexed_operand(em: &mut Em, idx: &str, bit: u8, mode: u8) -> String {
    if mode & M0_MODE == 0 {
        return if mode & bit != 0 { idx.to_string() } else { "0".to_string() };
    }
    let (t, p) = (em.t(), em.p());
    em.line(format!("and.b32 {t}, %s{M0}, {:#x}; setp.ne.u32 {p}, {t}, 0", (bit as u32) << 12));
    if mode & EN_MODE != 0 {
        em.line(format!("and.b32 {t}, {MODE}, {:#x}; setp.ne.and.u32 {p}, {t}, 0, {p}", 1u32 << 27));
    }
    em.line(format!("selp.b32 {t}, {idx}, 0, {p}"));
    t
}

/// A vector instruction while GPR indexing is known only at run time (`M0_MODE`): its indexed form
/// (`gfx9::indexed_any`) if indexing is on and M0[15:12] names an operand, else its plain one.
pub(super) fn indexed_at_run_time(em: &mut Em, i: &Inst, mode: u8) -> Result<()> {
    let (t, p, at) = (em.t(), em.p(), i.offset);
    em.line(format!("and.b32 {t}, %s{M0}, 0xF000; setp.ne.u32 {p}, {t}, 0"));
    if mode & EN_MODE != 0 {
        em.line(format!("and.b32 {t}, {MODE}, {:#x}; setp.ne.and.u32 {p}, {t}, 0, {p}", 1u32 << 27));
    }
    em.line(format!("@!{p} bra.uni ZG{at}_P"));
    let start = em.body.len();
    super::indexed_any(em, i, mode)?;
    let text = em.body.split_off(start);
    em.body.push_str(&relabel(&text, "_g"));
    em.line(format!("bra.uni ZG{at}_E"));
    let _ = writeln!(em.body, "ZG{at}_P:");
    em.gpr_idx = None;
    let done = super::valu(em, i);
    em.gpr_idx = Some(mode);
    done?;
    em.commit();
    let _ = writeln!(em.body, "ZG{at}_E:");
    Ok(())
}

/// Whether GFX12's VGPR MSBs are known only at run time, in MODE[19:12] of `%s128`.
pub(crate) fn msb_dynamic(em: &Em) -> bool {
    em.scalar.msb_dynamic
}

/// `s_set_vgpr_msb` of `msb`: known from here on in address order, or in MODE[19:12] when they are read at run time.
pub(crate) fn set_vgpr_msb(em: &mut Em, msb: u8) {
    if em.scalar.msb_dynamic {
        let bits = (msb.rotate_left(2) as u32) << 12;
        em.line(format!("and.b32 {MODE}, {MODE}, {:#x}; or.b32 {MODE}, {MODE}, {bits:#x}", !0xF_F000u32));
    } else {
        em.vgpr_msb = msb;
    }
}

/// A write of GFX12's VGPR MSBs (MODE bits `field` & 19:12, from bit `offset`): to `Em::vgpr_msb` from an
/// immediate, or to MODE[19:12] in `%s128` when the code writes them from a register anywhere (`Plan::msb_reg`).
pub(crate) fn vgpr_msb_write(em: &mut Em, i: &Inst, offset: u32, field: u32) -> Result<()> {
    let msb = field & 0xF_F000;
    if !em.scalar.msb_dynamic {
        let Operand::Lit(v) = i.src[0] else { return unsupported("VGPR MSBs from a register outside the plan") };
        let mode = (em.vgpr_msb.rotate_left(2) as u32) << 12;
        let mode = (mode & !msb) | (v << offset & msb);
        em.vgpr_msb = ((mode >> 12) as u8).rotate_right(2);
        return Ok(());
    }
    let t = em.t();
    match (i.src[0], i.dst) {
        (Operand::Lit(v), _) => em.line(format!("mov.b32 {t}, {:#x}", v << offset & msb)),
        (_, Operand::S(r)) => em.line(format!("shl.b32 {t}, %s{r}, {offset}; and.b32 {t}, {t}, {msb:#x}")),
        (_, o) => return unsupported(format!("setreg source {o:?}")),
    }
    em.line(format!("and.b32 {MODE}, {MODE}, {:#x}; or.b32 {MODE}, {MODE}, {t}", !msb));
    Ok(())
}

/// Registers standing for the VGPR operands of an instruction under run-time MSBs: operand k's from
/// `MSB_PLACES + 64 k`, past GFX12's 1,024 VGPRs.
const MSB_PLACES: u16 = 1024;

/// GFX12's instruction `i` (run by `run`) under VGPR MSBs known only at run time: each VGPR operand an MSB field
/// offsets is read, by the field's value, from the one of its four registers (256 apart) into a register of its
/// own, the instruction runs on those, and a destination (read first, as lanes it does not write keep theirs) is
/// written back the same way. A register past v1023 reads 0 and is not written.
pub(crate) fn dynamic_msb(em: &mut Em, i: &Inst, run: fn(&mut Em, &Inst) -> Result<()>) -> Result<()> {
    // (placeholder, register, field, destination) of each operand.
    let mut places: Vec<(u16, u16, u32, bool)> = Vec::new();
    let mut place = |i: &Inst| {
        let mut w = Inst { dual: None, ..i.clone() };
        for f in 0..4u32 {
            let high = crate::gfx12::high_vgprs(i, 1 << (2 * f));
            for k in 0..4 {
                let (o, h) = if k == 3 { (i.dst, high.dst) } else { (i.src[k], high.src[k]) };
                if let Operand::V(n) = o
                    && o != h
                {
                    let ph = MSB_PLACES + 64 * places.len() as u16;
                    places.push((ph, n, f, k == 3));
                    *(if k == 3 { &mut w.dst } else { &mut w.src[k] }) = Operand::V(ph);
                }
            }
        }
        w
    };
    let mut j = place(i);
    if let Some(y) = &i.dual {
        j.dual = Some(Box::new(place(y)));
    }
    let start = em.body.len();
    run(em, &j)?;
    em.commit();
    let text = em.body.split_off(start);
    let used = crate::registers(&text);
    let mut back = Vec::new();
    for &(ph, n, f, dst) in &places {
        let fv = em.t();
        em.line(format!("bfe.u32 {fv}, {MODE}, {}, 2", 12 + (2 * f + 2) % 8));
        let p = em.p();
        for w in 0..64u16 {
            for h in 0..em.halves {
                if !used.contains(&crate::Reg::V(ph + w, h as u8)) {
                    continue;
                }
                let v = em.v(ph + w, h);
                em.line(format!("mov.b32 {v}, 0"));
                for q in 0..4u16 {
                    let r = n + w + 256 * q;
                    if r < 1024 {
                        let x = em.v(r, h);
                        em.line(format!("setp.eq.u32 {p}, {fv}, {q}; @{p} mov.b32 {v}, {x}"));
                        if dst {
                            back.push((fv.clone(), q, x, v.clone()));
                        }
                    }
                }
            }
        }
    }
    em.body.push_str(&text);
    let p = em.p();
    for (fv, q, x, v) in back {
        em.line(format!("setp.eq.u32 {p}, {fv}, {q}; @{p} mov.b32 {x}, {v}"));
    }
    Ok(())
}

/// `s_getreg_b32` of MODE (as known or kept), and of TRAPSTS / EXCP_FLAG_USER (as written); None for others.
fn getreg(em: &mut Em, i: &Inst) -> Option<Result<()>> {
    let (id, off, bits, _) = hwreg(i.imm);
    let family = em.scalar.family.unwrap_or(em.family);
    let v = em.t();
    if id == 1 {
        let msb = (em.vgpr_msb.rotate_left(2) as u32) << 12;
        if em.scalar.mode_reg {
            em.line(format!("or.b32 {v}, {MODE}, {msb:#x}"));
        } else {
            em.line(format!("mov.b32 {v}, {:#x}", em.mode | msb));
        }
    } else if id == trap_id(family) && em.scalar.excp {
        // The wave's: every lane's exception flags (each thread keeps its own).
        em.line(format!("redux.sync.or.b32 {v}, {TRAP}, 0xffffffff"));
    } else if id == trap_id(family) {
        em.line(format!("mov.b32 {v}, {}", if em.scalar.trap_reg { TRAP } else { "0" }));
    } else {
        return None;
    }
    let d = em.t();
    em.line(format!("bfe.u32 {d}, {v}, {off}, {bits}"));
    Some(put_scalar(em, i.dst, &d, Ty::B32))
}

/// A hardware register write, `s_setreg_imm32_b32` from its literal or `s_setreg_b32` from an SGPR, of the bits
/// the hardware lets a wave outside a trap handler write. MODE (all its bits are the shader's, the ISA says) is
/// kept and its rounding and denormal fields apply to later float instructions; its GPR_IDX_EN and VSKIP (GFX9)
/// switch GPR indexing and the skipping of vector instructions; DX10 clamp and IEEE select the clamp, minimum and
/// maximum rules, FP16_OVFL f16, FP8 and MFMA overflows; its exception enables and DEBUG are kept for `s_getreg` but change nothing
/// translated: no float exception is detected. TRAPSTS (GFX9, read/write) and EXCP_FLAG_USER (GFX12, writable by all)
/// are kept for `s_getreg`. The others are read-only or privileged (HW_ID, GPR_ALLOC, TBA, TMA, XCC_ID, the
/// performance snapshots, GFX12's STATE_PRIV, EXCP_FLAG_PRIV, TRAP_CTRL, XNACK registers...): the write changes
/// nothing, as on the hardware.
pub(crate) fn setreg(em: &mut Em, i: &Inst) -> Result<()> {
    let (id, offset, _, field) = hwreg(i.imm);
    let family = em.scalar.family.unwrap_or(em.family);
    let imm = if i.name == "s_setreg_imm32_b32" {
        let Operand::Lit(v) = i.src[0] else { return unsupported("setreg literal") };
        Some(v)
    } else {
        None
    };
    let reg = match (imm, i.dst) {
        (None, Operand::S(n)) => Some(n),
        (None, o) => return unsupported(format!("setreg source {o:?}")),
        _ => None,
    };
    // The new bits, in place.
    let value = |em: &mut Em| match (imm, reg) {
        (Some(v), _) => format!("{:#x}", v << offset & field),
        (_, r) => {
            let t = em.t();
            em.line(format!("shl.b32 {t}, %s{}, {offset}; and.b32 {t}, {t}, {field:#x}", r.unwrap()));
            t
        }
    };
    if id == trap_id(family) {
        if em.scalar.trap_reg {
            let v = value(em);
            em.line(format!("and.b32 {TRAP}, {TRAP}, {:#x}; or.b32 {TRAP}, {TRAP}, {v}", !field));
        }
        return Ok(());
    }
    if id != 1 {
        return Ok(());
    }
    let field = field & !msb_bits(family);
    if field == 0 {
        return Ok(());
    }
    match imm {
        Some(v) => {
            em.mode = (em.mode & !field) | (v << offset & field);
            em.scalar.known |= field & TRACKED;
        }
        None => em.scalar.known &= !field,
    }
    if em.scalar.mode_reg {
        let v = value(em);
        em.line(format!("and.b32 {MODE}, {MODE}, {:#x}; or.b32 {MODE}, {MODE}, {v}", !field));
    }
    if family == Family::Gfx9 && field & 1 << 27 != 0 {
        // GPR_IDX_EN: indexing the operands M0[15:12] names.
        em.gpr_idx = match (imm, em.scalar.m0_mode) {
            (Some(v), _) if v << offset & 1 << 27 == 0 => None,
            (Some(_), Some(mode)) => Some(mode),
            // The operands M0[15:12] names at run time (`indexed_operand`).
            (Some(_), None) => Some(M0_MODE),
            (None, _) => Some(M0_MODE | EN_MODE),
        };
    }
    if family == Family::Gfx9 && field & 1 << 28 != 0 {
        // VSKIP.
        em.vskip = match imm {
            Some(v) if v << offset & 1 << 28 == 0 => None,
            _ => {
                let (t, p) = (em.t(), em.p());
                em.line(format!("and.b32 {t}, {MODE}, {:#x}; setp.ne.u32 {p}, {t}, 0", 1u32 << 28));
                Some(p)
            }
        };
        em.refresh_exec();
    }
    Ok(())
}

/// `s_round_mode` (MODE[3:0] = SIMM16[3:0]) and `s_denorm_mode` (MODE[7:4] = SIMM16[3:0]).
pub(crate) fn mode_imm(em: &mut Em, i: &Inst) -> Result<()> {
    let (field, v) =
        if i.name == "s_round_mode" { (0xF, i.imm as u32 & 0xF) } else { (0xF0, (i.imm as u32 & 0xF) << 4) };
    em.mode = (em.mode & !field) | v;
    em.scalar.known |= field;
    if em.scalar.mode_reg {
        em.line(format!("and.b32 {MODE}, {MODE}, {:#x}; or.b32 {MODE}, {MODE}, {v:#x}", !field));
    }
    Ok(())
}

// Program control.

/// The program control instructions with code of their own here; None for others.
pub(super) fn sopp(em: &mut Em, i: &Inst) -> Option<Result<()>> {
    if i.name == "s_set_gpr_idx_off" && em.scalar.mode_reg {
        // MODE.GPR_IDX_EN off; the rest is `gfx9::sopp`'s.
        em.line(format!("and.b32 {MODE}, {MODE}, {:#x}", !(1u32 << 27)));
    }
    match i.name {
        // M0[15:12] = SIMM16[3:0]: the operands indexing applies to while on.
        "s_set_gpr_idx_mode" => {
            let mode = (i.imm & 15) as u8;
            em.line(format!("bfi.b32 %s{M0}, {mode}, %s{M0}, 12, 4"));
            em.scalar.m0_mode = Some(mode);
            // Known again, unless whether indexing is on is not.
            if em.gpr_idx.is_some_and(|m| m & EN_MODE == 0) {
                em.gpr_idx = Some(mode);
            }
        }
        // Debug-conditional branches: no debugger sets COND_DBG_USER or COND_DBG_SYS.
        n if n.starts_with("s_cbranch_cdbg") => {}
        // Hints and trace data.
        "s_monitor_sleep" | "s_ttracedata_imm" => {}
        // SIMM16[0] kills the wave.
        "s_setkill" if i.imm & 1 == 0 => {}
        "s_setkill" => em.end_program(),
        // Halting waits for a debugger to resume the wave; with none, it would never end: the wave traps instead.
        "s_sethalt" if i.imm & 1 == 0 => {}
        "s_sethalt" | "s_sendmsghalt" => em.line("trap"),
        _ => return None,
    }
    Some(Ok(()))
}

// Scalar memory.

/// The scalar memory instructions with code of their own here; None for others.
pub(super) fn smem(em: &mut Em, i: &Inst) -> Option<Result<()>> {
    Some(match i.name {
        // Probes and discards of the scalar cache: nothing to do (stores here reach memory as they run).
        "s_atc_probe" | "s_atc_probe_buffer" | "s_dcache_discard" | "s_dcache_discard_x2" => Ok(()),
        n if n.starts_with("s_scratch_") => scratch(em, i),
        "s_atomic_inc_x2" | "s_atomic_dec_x2" | "s_buffer_atomic_inc_x2" | "s_buffer_atomic_dec_x2" => wrapping(em, i),
        _ => return None,
    })
}

/// `s_scratch_load` / `s_scratch_store` of 1, 2 or 4 dwords at SBASE + OFFSET + SOFFSET * 64 in the wave's
/// scratch, which interleaves its lanes' dwords (dword d of lane l at 256 d + 4 l, AMDGPUUsage's wavefront view of
/// private memory). SBASE counts from the wave's scratch base, which this translation's scratch SGPRs hold as 0.
/// Each dword is lane l's own: it is read by every thread from its private memory and taken from l's, or stored
/// by l's thread.
fn scratch(em: &mut Em, i: &Inst) -> Result<()> {
    let n = match &i.name[i.name.len() - 2..] {
        "x2" => 2,
        "x4" => 4,
        _ => 1,
    };
    let Operand::S(data) = i.dst else { return unsupported("scalar scratch data") };
    let Operand::S(base) = i.src[0] else { return unsupported("scalar scratch base") };
    em.uses_scratch = true;
    let w = em.t();
    em.line(format!("add.u32 {w}, %s{base}, {}", i.imm));
    if let Operand::S(off) = i.src[1] {
        let t = em.t();
        em.line(format!("shl.b32 {t}, %s{off}, 6; add.u32 {w}, {w}, {t}"));
    }
    em.line(format!("and.b32 {w}, {w}, 0xFFFFFFFC"));
    let store = i.name.contains("store");
    for k in 0..n {
        let (a, lane, own) = (em.t(), em.t(), em.p());
        em.line(format!(
            "add.u32 {a}, {w}, {}; bfe.u32 {lane}, {a}, 2, 6; shr.u32 {a}, {a}, 8; shl.b32 {a}, {a}, 2",
            4 * k
        ));
        let half = |em: &mut Em, h: usize| {
            let x = em.d();
            em.line(format!("cvt.u64.u32 {x}, {a}; add.u64 {x}, {x}, %priv{h}"));
            x
        };
        let reg = format!("%s{}", data as usize + k);
        if store {
            for h in 0..em.halves {
                let (x, l) = (half(em, h), em.t());
                em.line(format!("add.u32 {l}, %lane, {}; setp.eq.u32 {own}, {lane}, {l}", 32 * h));
                em.line(format!("@{own} st.local.b32 [{x}], {reg}"));
            }
        } else {
            let (v, got, from) = (em.t(), em.t(), em.t());
            em.line(format!("and.b32 {from}, {lane}, 31"));
            for h in 0..em.halves {
                let (x, mine) = (half(em, h), em.t());
                em.line(format!("ld.local.b32 {mine}, [{x}]; shfl.sync.idx.b32 {got}, {mine}, {from}, 31, -1"));
                if h == 0 {
                    em.line(format!("mov.b32 {v}, {got}"));
                } else {
                    em.line(format!("setp.ge.u32 {own}, {lane}, 32; @{own} mov.b32 {v}, {got}"));
                }
            }
            em.line(format!("mov.b32 {reg}, {v}"));
        }
    }
    Ok(())
}

/// The 64-bit `inc` / `dec` scalar atomics, which wrap at the operand (inc: old >= src ? 0 : old + 1; dec: old == 0
/// || old > src ? src : old - 1): a compare-and-swap loop of the warp's first thread, whose old value (with glc)
/// every thread then has.
fn wrapping(em: &mut Em, i: &Inst) -> Result<()> {
    let Operand::S(data) = i.dst else { return unsupported("scalar atomic data") };
    let inc = i.name.contains("_inc_");
    let a = smem_address(em, i)?;
    let (s, old, new, seen) = (em.d(), em.d(), em.d(), em.d());
    let (first, p, q, lane) = (em.p(), em.p(), em.p(), em.t());
    let at = i.offset;
    em.line(format!("mov.b64 {s}, {{%s{data}, %s{}}}; mov.b64 {old}, 0", data + 1));
    em.line(format!("mov.u32 {lane}, %laneid; setp.ne.u32 {first}, {lane}, 0; @{first} bra ZA{at}_E"));
    em.line(format!("ld.relaxed.gpu.b64 {old}, [{a}]"));
    let _ = writeln!(em.body, "ZA{at}_L:");
    if inc {
        em.line(format!("setp.ge.u64 {p}, {old}, {s}; add.u64 {new}, {old}, 1; @{p} mov.b64 {new}, 0"));
    } else {
        em.line(format!("setp.eq.u64 {p}, {old}, 0; setp.gt.u64 {q}, {old}, {s}; or.pred {p}, {p}, {q}"));
        em.line(format!("sub.u64 {new}, {old}, 1; @{p} mov.b64 {new}, {s}"));
    }
    em.line(format!("atom.cas.b64 {seen}, [{a}], {old}, {new}; setp.ne.u64 {p}, {seen}, {old}"));
    em.line(format!("mov.b64 {old}, {seen}; @{p} bra ZA{at}_L"));
    let _ = writeln!(em.body, "ZA{at}_E:");
    if i.mods.cache & 1 == 1 {
        let (lo, hi) = (em.t(), em.t());
        em.line(format!("mov.b64 {{{lo}, {hi}}}, {old}"));
        em.line(format!(
            "shfl.sync.idx.b32 %s{data}, {lo}, 0, 31, -1; shfl.sync.idx.b32 %s{}, {hi}, 0, 31, -1",
            data + 1
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/scalar.rs"]
mod tests;
