//! Translates one AMD GPU kernel into a PTX entry for the CUDA driver's JIT.
//!
//! A wave runs on one warp: with 64 lanes each thread holds two ("halves": thread `l` runs lanes `l` and `l + 32`),
//! so every cross-lane operation stays inside the warp; a wave32 (GFX12) lane is a thread. AMD control flow is scalar, the same for the whole wave,
//! and becomes uniform branches; the exec mask predicates each lane's writes. Every thread keeps its own, identical
//! copy of the scalar registers. A lane mask in a scalar register pair holds half `h`'s lanes in register `h`, at
//! bit `%laneid`: one ballot per half writes it, one AND reads a lane's bit.
//!
//! The entry takes two parameters: the kernarg segment, whose generic address the kernel gets in its kernarg
//! SGPRs, and an HSA kernel dispatch packet, which holds the workgroup size and is what the dispatch pointer
//! points to.

mod gfx12;
mod gfx9;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use zlocm_isa::gfx9::{Inst, Operand};
use zlocm_isa::{Family, Profile};
use zlocm_loader::kernel::{Image, Kernel, UserSgpr};

/// The PTX entry's name.
pub const ENTRY: &str = "zlocm_kernel";

/// Size of the dispatch packet parameter.
pub const PACKET_BYTES: usize = 64;

/// Bytes of PTX functions past which a module is also given in parts (`Module::parts`): 4 MB, or
/// `ZLOCM_SPLIT_BYTES` (tests set 0, to have every kernel with functions in parts).
fn split_bytes() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("ZLOCM_SPLIT_BYTES").ok().and_then(|v| v.parse().ok()).unwrap_or(4 << 20))
}

/// A translated kernel.
#[derive(Clone, Debug)]
pub struct Module {
    pub ptx: String,
    /// The same kernel in parts, when its functions are more than `split_bytes()` of PTX (torch's dtype-casting ones):
    /// the kernel's module, declaring the functions it calls, then one module per function, declaring its callees.
    /// Each compiles to a relocatable object and their link is the kernel; a function's module depends on that
    /// function (and its callees) alone, so its object serves every kernel calling it. Empty otherwise.
    pub parts: Vec<String>,
    /// Lanes of one wave, and the threads a wave takes on the GPU.
    pub wave_size: u32,
    pub threads_per_wave: u32,
    /// Static shared memory (LDS) bytes; dynamic LDS is added at launch.
    pub group_segment_bytes: u32,
    /// Bytes of the kernarg parameter.
    pub kernarg_bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The kernel needs an instruction or feature the translator lacks.
    Unsupported(String),
    Decode(zlocm_isa::gfx9::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
            Error::Decode(e) => write!(f, "decode: {e}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn unsupported<T>(what: impl Into<String>) -> Result<T> {
    Err(Error::Unsupported(what.into()))
}

/// Generic-address apertures zlocm gives LDS and scratch (`src_shared_base`, `src_private_base`): above any
/// CUDA virtual address, so a FLAT access tells them apart by the high dword.
pub const SHARED_APERTURE: u64 = 0x0001_0000_0000_0000;
pub const PRIVATE_APERTURE: u64 = 0x0002_0000_0000_0000;

/// 2/pi in binary, as `v_trig_preop_f64` reads it (the table LLVM folds the instruction with).
pub const TWO_BY_PI: [u32; 37] = [
    0xa2f9836e, 0x4e441529, 0xfc2757d1, 0xf534ddc0, 0xdb629599, 0x3c439041, 0xfe5163ab, 0xdebbc561, 0xb7246e3a,
    0x424dd2e0, 0x06492eea, 0x09d1921c, 0xfe1deb1c, 0xb129a73e, 0xe88235f5, 0x2ebb4484, 0xe99c7026, 0xb45f7e41,
    0x3991d639, 0x835339f4, 0x9c845f8b, 0xbdf9283b, 0x1ff897ff, 0xde05980f, 0xef2f118b, 0x5a0a6d1f, 0x6d367ecf,
    0x27cb09b7, 0x4f463f66, 0x9e5fea2d, 0x7527bac7, 0xebe5f17b, 0x3d0739f7, 0x8a5292ea, 0x6bfb5fb1, 0x1f8d5d08,
    0x56033046,
];

/// Unaligned 16- and 32-bit loads and stores at a generic address, byte by byte (little-endian, as AMD's).
const UNALIGNED: &str = "\
.func (.param .b32 r) zlocm_ld16(.param .b64 a)
{
\t.reg .b64 %a; .reg .b32 %r, %b;
\tld.param.b64 %a, [a]; ld.u8 %r, [%a]; ld.u8 %b, [%a+1]; shl.b32 %b, %b, 8; or.b32 %r, %r, %b;
\tst.param.b32 [r], %r; ret;
}
.func (.param .b32 r) zlocm_ld32(.param .b64 a)
{
\t.reg .b64 %a; .reg .b32 %r, %b;
\tld.param.b64 %a, [a]; ld.u8 %r, [%a]; ld.u8 %b, [%a+1]; shl.b32 %b, %b, 8; or.b32 %r, %r, %b;
\tld.u8 %b, [%a+2]; shl.b32 %b, %b, 16; or.b32 %r, %r, %b; ld.u8 %b, [%a+3]; shl.b32 %b, %b, 24; or.b32 %r, %r, %b;
\tst.param.b32 [r], %r; ret;
}
.func zlocm_st16(.param .b64 a, .param .b32 v)
{
\t.reg .b64 %a; .reg .b32 %v, %b;
\tld.param.b64 %a, [a]; ld.param.b32 %v, [v]; st.u8 [%a], %v; shr.u32 %b, %v, 8; st.u8 [%a+1], %b;
\tret;
}
.func zlocm_st32(.param .b64 a, .param .b32 v)
{
\t.reg .b64 %a; .reg .b32 %v, %b;
\tld.param.b64 %a, [a]; ld.param.b32 %v, [v]; st.u8 [%a], %v; shr.u32 %b, %v, 8; st.u8 [%a+1], %b;
\tshr.u32 %b, %v, 16; st.u8 [%a+2], %b; shr.u32 %b, %v, 24; st.u8 [%a+3], %b;
\tret;
}

";

/// Scalar registers a trapping wave prints.
pub const TRAP_SGPRS: usize = 24;

/// Translates `kernel`, compiled for `profile`, for NVIDIA `sm_<sm>`. `image` is its code object, where the
/// functions the kernel calls are. Where that is loaded in device memory (what `s_getpc_b64` returns addresses in)
/// is the entry's `codebase` parameter, so the PTX is the same in every process and caches.
pub fn translate(kernel: &Kernel, image: &Image, profile: &Profile, sm: u32) -> Result<Module> {
    let family = profile.family;
    let d = &kernel.descriptor;
    let wave = if family == Family::Gfx12 { 32 } else { 64 };
    if kernel.wavefront_size != wave || d.wavefront_size32() != (wave == 32) {
        return unsupported(format!("wave{} kernel for {}", kernel.wavefront_size, profile.name));
    }
    if d.kernel_code_properties >> 11 & 1 == 1 {
        return unsupported("dynamic stack");
    }
    // The kernel and the functions it calls (and they call), each translated once: a function is a PTX `.func`.
    let mut units = vec![unit(image, kernel.entry as u32, Some(kernel), family)?];
    let mut index = std::collections::HashMap::from([(kernel.entry as u32, 0usize)]);
    let mut next = 0;
    while next < units.len() {
        // A candidate of a run-time choice that is not a function (an address the code computes for something
        // else) is dropped from the choice: a call there traps.
        let mut dropped = BTreeSet::new();
        for t in units[next].calls.values().flatten().copied().collect::<BTreeSet<_>>() {
            if let std::collections::hash_map::Entry::Vacant(e) = index.entry(t) {
                let chosen_only = units[next].calls.values().all(|c| c.len() > 1 || c[0] != t);
                match unit(image, t, None, family) {
                    Ok(u) => {
                        e.insert(units.len());
                        units.push(u);
                    }
                    Err(_) if chosen_only => {
                        dropped.insert(t);
                    }
                    Err(err) => return Err(err),
                }
            }
        }
        for c in units[next].calls.values_mut() {
            c.retain(|t| !dropped.contains(t));
            if c.is_empty() {
                return unsupported("call target not known");
            }
        }
        next += 1;
    }
    let max_group = match kernel.max_flat_workgroup_size {
        0 => 1024,
        n => n.min(1024),
    };
    let trace_at = trace_points(&kernel.name);
    let mut shared = Shared {
        uses_named_barriers: units.iter().flat_map(|u| &u.insts).any(gfx12::is_named_barrier),
        ..Shared::default()
    };
    let mut ems = Vec::new();
    let mut units_shared = Vec::new();
    for (k, u) in units.iter().enumerate() {
        let mut em = Em::new(wave as usize / 32);
        em.family = family;
        em.func = k > 0;
        em.jumps = u.jumps.clone();
        em.calls = u.calls.clone();
        em.local_calls = u.local_calls.clone();
        em.dead = u.dead.clone();
        em.indirect = u.indirect.iter().copied().collect();
        em.targets.extend(u.jumps.values().copied());
        em.targets.extend(u.local_calls.values().copied());
        em.targets.extend(u.indirect.iter().copied());
        let skips = needless_skips(&u.insts);
        em.targets
            .extend(u.insts.iter().filter(|i| gfx9::is_branch(i) && !skips.contains(&i.offset)).map(Inst::target));
        em.traces = std::mem::take(&mut shared.traces);
        let traces_before = em.traces.len();
        if k == 0 {
            em.max_threads = max_group.div_ceil(wave) * 32;
            // Granules of 8 (unified VGPRs and AGPRs on gfx950; AGPRs are not indexed here), of 16 on gfx1250
            // (1024 VGPRs).
            let (granule, most) = if family == Family::Gfx12 { (16, 1024) } else { (8, 256) };
            em.vgprs = ((((d.compute_pgm_rsrc1 & 0x3f) + 1) * granule) as u16).min(most);
            em.prologue(kernel)?;
            if shared.uses_named_barriers {
                gfx12::clear_named_barriers(&mut em);
            }
        } else {
            em.function_prologue();
        }
        let mut end = None;
        for i in &u.insts {
            if end.is_some_and(|e| e != i.offset) {
                // Between pieces of code: not reached.
                em.line("trap");
            }
            end = Some(i.offset + i.len);
            if em.targets.contains(&i.offset) {
                let _ = writeln!(em.body, "L{}:", i.offset);
            }
            if let Some(regs) = trace_at.get(&i.offset) {
                em.trace(i.offset, &regs.iter().map(String::as_str).collect::<Vec<_>>());
            }
            if skips.contains(&i.offset) {
                continue;
            }
            let i = &agprs_as_vgprs(i);
            let start = em.body.len();
            match family {
                Family::Gfx9 => gfx9::inst(&mut em, i),
                Family::Gfx12 => gfx12::inst(&mut em, i),
            }
            .map_err(|e| match e {
                Error::Unsupported(s) => Error::Unsupported(format!("{s} (at {:#x}: {})", i.offset, i.name)),
                e => e,
            })?;
            em.commit();
            if writes_exec(&em.body[start..]) {
                em.refresh_exec();
            }
            // Between instructions: where `split_runs` may cut.
            let _ = writeln!(em.body, "\t//@cut");
        }
        em.line("trap");
        if em.func {
            let _ = writeln!(em.body, "ZRET:\n\t//@store\n\tret;");
        }
        em.uses_tracebuf = em.traces.len() > traces_before;
        shared.traces = std::mem::take(&mut em.traces);
        shared.trace_values = shared.trace_values.max(em.trace_values);
        shared.uses_trap_print |= em.uses_trap_print;
        shared.uses_two_by_pi |= em.uses_two_by_pi;
        shared.uses_unaligned |= em.uses_unaligned;
        shared.uses_scratch |= em.uses_scratch;
        // What this function's own module (`Module::parts`) declares.
        units_shared.push(Shared {
            uses_trap_print: em.uses_trap_print,
            uses_two_by_pi: em.uses_two_by_pi,
            uses_unaligned: em.uses_unaligned,
            helpers: em.helpers.clone(),
            ..Shared::default()
        });
        shared.helpers.append(&mut em.helpers);
        ems.push(em);
    }
    // The registers each function's state is: those it and the functions it calls name, passed in and out.
    let own: Vec<BTreeSet<Reg>> = ems.iter().map(|em| registers(&em.body)).collect();
    let mut closure = own.clone();
    loop {
        let mut changed = false;
        for (k, u) in units.iter().enumerate() {
            for t in u.calls.values().flatten() {
                let add: Vec<Reg> = closure[index[t]].difference(&closure[k]).copied().collect();
                changed |= !add.is_empty();
                closure[k].extend(add);
            }
        }
        if !changed {
            break;
        }
    }
    let kernarg_bytes = kernel.kernarg_size.max(d.kernarg_size).max(8).next_multiple_of(8);
    shared.large_params = kernarg_bytes as usize + PACKET_BYTES + 8 > 4352;
    let scratch = kernel.private_segment_fixed_size.max(d.private_segment_fixed_size);
    let mut funcs = String::new();
    let mut protos = String::new();
    let mut entry = String::new();
    // Each function's declaration and definition, for `Module::parts`.
    let mut heads = BTreeMap::new();
    let mut defs = Vec::new();
    for (k, mut em) in ems.into_iter().enumerate() {
        let layout = |k: usize| closure[k].iter().copied().collect::<Vec<_>>();
        // Calls, now that every callee's state is known.
        let mut body = String::with_capacity(em.body.len());
        for line in em.body.lines() {
            match line.trim_start().strip_prefix("//@") {
                Some(m) if m.starts_with("call ") => {
                    let t: u32 = m[5..].parse().unwrap();
                    body.push_str(&call_sequence(&format!("zlocm_f{t}"), &layout(index[&t]), em.halves, false));
                }
                Some("cut") => body.push_str("\t//@cut\n"),
                Some("load") => body.push_str(&move_state(&layout(k), "zi", true)),
                Some("store") => body.push_str(&move_state(&layout(k), "zo", false)),
                _ => {
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
        // Long straight runs as functions of their own (`split_runs`), defined before their caller.
        let (body, pieces) = split_runs(&body, units[k].entry, &mut em);
        em.body = body;
        let vregs: BTreeSet<u16> =
            closure[k].iter().filter_map(|r| if let Reg::V(n, _) = r { Some(*n) } else { None }).collect();
        if k == 0 {
            let head = format!(
                ".visible .entry {ENTRY}(.param .align 16 .b8 kernarg[{kernarg_bytes}], .param .align 8 .b8 packet[{PACKET_BYTES}], .param .u64 codebase)\n.maxntid {}, 1, 1",
                em.max_threads
            );
            let scratch = (shared.uses_scratch || scratch > 0).then_some(scratch);
            entry = format!("{pieces}{}", em.function(&head, &vregs, scratch));
        } else {
            let bytes = state_bytes(closure[k].len());
            let head = format!(
                ".func (.param .align 16 .b8 zo[{bytes}]) zlocm_f{}(.param .align 16 .b8 zi[{bytes}], .param .b64 zc, .param .b64 zp0, .param .b64 zp1)",
                units[k].entry
            );
            let _ = writeln!(protos, "{head};");
            let def = em.function(&head, &vregs, None);
            let def = match pieces.is_empty() {
                true => def,
                // Visible (a part of its own, `Module::parts`) is the function, not its pieces.
                false => format!("{pieces}{SPLIT_MARK}{def}"),
            };
            funcs.push_str(&def);
            heads.insert(units[k].entry, head);
            defs.push((k, def));
        }
    }
    let mut parts = Vec::new();
    if !defs.is_empty()
        && funcs.len() >= split_bytes().max(1)
        && shared.traces.is_empty()
        && !shared.uses_named_barriers
    {
        // The declarations of the functions unit k calls.
        let externs = |k: usize| -> String {
            let callees: BTreeSet<u32> = units[k].calls.values().flatten().copied().collect();
            callees.iter().map(|t| format!(".extern {};\n", heads[t])).collect()
        };
        let kernel_part = Shared { large_params: shared.large_params, ..std::mem::take(&mut units_shared[0]) };
        parts.push(kernel_part.module(sm, &externs(0), "", &entry));
        for (k, def) in &defs {
            let def = match def.split_once(SPLIT_MARK) {
                Some((pieces, def)) => format!("{pieces}.visible {def}"),
                None => format!(".visible {def}"),
            };
            parts.push(units_shared[*k].module(sm, &externs(*k), &def, ""));
        }
    }
    let funcs = funcs.replace(SPLIT_MARK, "");
    Ok(Module {
        ptx: shared.module(sm, &protos, &funcs, &entry),
        parts,
        wave_size: wave,
        threads_per_wave: 32,
        group_segment_bytes: kernel.group_segment_fixed_size.max(d.group_segment_fixed_size),
        kernarg_bytes,
    })
}

/// Lines of a region past which `split_runs` makes it a function: ptxas's time and memory grow faster than the
/// size of a function (one of 590,000 lines, with a block of 230,000, took it over 50 GB, even at -O0).
/// `ZLOCM_RUN_LINES` sets another (tests cut small kernels with it).
fn run_lines() -> usize {
    std::env::var("ZLOCM_RUN_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(16_000).max(1)
}

/// Between a function's pieces and its definition in `defs`, so that parts can make the function alone visible.
const SPLIT_MARK: &str = "//@pieces\n";

/// The label a branch line jumps to.
fn branch_target(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    words.find(|w| *w == "bra" || w.starts_with("bra."))?;
    words.next()?.strip_suffix(';')
}

/// The label a line defines.
fn label_of(line: &str) -> Option<&str> {
    line.strip_suffix(':').filter(|l| !l.starts_with('\t') && !l.contains(' '))
}

/// `body` (a function's, after its calls are made) with regions of `run_lines()` lines or more cut, at instruction
/// boundaries (`//@cut`), into pieces that are functions called with the state they name; and the pieces' PTX.
/// A region is entered only at its start: every branch to a label it defines is in it (a label at its start stays
/// in the caller, before the call). Its branches out are its exits: the piece returns which it took, and the
/// caller branches there. A piece must be whole: its braces balance, no temporary it names is named outside it, it
/// holds no return, and it names nothing only the kernel or the function has (the dispatch packet, kernel
/// parameters, trap and trace buffers): a line that does ends the region. Each piece starts as a called function does and ends writing its state
/// back; the caller then derives its exec predicates again (EXEC may have changed, and the predicates may have
/// been made first in the piece).
fn split_runs(body: &str, entry: u32, em: &mut Em) -> (String, String) {
    use std::collections::{HashMap, HashSet};
    // The temporaries a line names.
    let temps = |text: &str, out: &mut Vec<(u8, u32)>| {
        out.clear();
        let b = text.as_bytes();
        let mut i = 0;
        while let Some(k) = text[i..].find('%') {
            let at = i + k + 1;
            i = at;
            if let Some(&c @ (b't' | b'd' | b'p')) = b.get(at) {
                let end = (at + 1..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
                if end > at + 1 && !b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                    out.push((c, text[at + 1..end].parse().unwrap_or(0)));
                }
            }
        }
    };
    let run_lines = run_lines();
    if body.lines().count() < run_lines {
        return (body.replace("\t//@cut\n", ""), String::new());
    }
    let mut named = Vec::new();
    let mut all = HashMap::<(u8, u32), usize>::new();
    let mut refs = HashMap::<&str, usize>::new();
    // The line of the last branch to each label.
    let mut last = HashMap::<&str, usize>::new();
    for (k, l) in body.lines().enumerate() {
        temps(l, &mut named);
        for t in &named {
            *all.entry(*t).or_default() += 1;
        }
        if let Some(t) = branch_target(l) {
            *refs.entry(t).or_default() += 1;
            last.insert(t, k);
        }
    }
    /// What makes the run whole, kept as lines join it.
    #[derive(Default)]
    struct Region<'a> {
        lines: Vec<&'a str>,
        // Temporaries it names, and how many of them are also named outside it.
        own: HashMap<(u8, u32), usize>,
        partial: usize,
        // Branches in it by target, the labels it defines, and how many of those have branches outside it.
        inside: HashMap<&'a str, usize>,
        defined: HashSet<&'a str>,
        entered: usize,
        depth: i64,
        unbalanced: bool,
    }
    let mut run = Region::default();
    // Branches to each label so far (before the line at hand).
    let mut seen = HashMap::<&str, usize>::new();
    // The caller's body is `out` from here (`em.body` holds what `refresh_exec` writes).
    em.body.clear();
    let mut out = String::with_capacity(body.len());
    let mut pieces = String::new();
    let flush = |run: &mut Region, out: &mut String| {
        for l in run.lines.drain(..) {
            out.push_str(l);
            out.push('\n');
        }
        *run = Region::default();
    };
    for (k, line) in body.lines().enumerate() {
        if line == "\t//@cut" {
            if run.lines.len() < run_lines {
                continue;
            }
            let whole = !run.unbalanced && run.depth == 0 && run.entered == 0 && run.partial == 0;
            if whole {
                let text: String = run.lines.iter().flat_map(|l| [*l, "\n"]).collect();
                // Exits in the order first taken; a branch out goes to the piece's ZX<k>.
                let mut exits: Vec<&str> = Vec::new();
                let mut code = String::with_capacity(text.len());
                for l in &run.lines {
                    match branch_target(l).filter(|t| !run.defined.contains(t)) {
                        Some(t) => {
                            let k = exits.iter().position(|e| *e == t).unwrap_or_else(|| {
                                exits.push(t);
                                exits.len() - 1
                            });
                            let at = l.rfind(t).unwrap_or(l.len());
                            let _ = writeln!(code, "{}ZX{}{}", &l[..at], k + 1, &l[at + t.len()..]);
                        }
                        None => {
                            code.push_str(l);
                            code.push('\n');
                        }
                    }
                }
                let name = format!("zlocm_c{entry}_{}", pieces.matches(".func").count());
                // The state it names, and EXEC, from which it derives its exec predicates.
                let mut regs = registers(&text);
                regs.extend((0..em.halves).map(|h| Reg::S(zlocm_isa::gfx9::EXEC + h as u8)));
                let regs: Vec<Reg> = regs.into_iter().collect();
                pieces.push_str(&piece(&name, &regs, &code, exits.len(), em));
                out.push_str(&call_sequence(&name, &regs, em.halves, !exits.is_empty()));
                // The exec predicates, which the piece may have set (the caller's may not be yet: those a kernel or
                // function starts with can be in it).
                em.refresh_exec();
                out.push_str(&std::mem::take(&mut em.body));
                for (k, e) in exits.iter().enumerate() {
                    let _ = writeln!(out, "\tsetp.eq.u32 %pzx, %zxc, {};\n\t@%pzx bra.uni {e};", k + 1);
                }
                run = Region::default();
            } else if run.lines.len() >= 8 * run_lines {
                flush(&mut run, &mut out);
            }
            continue;
        }
        // A label branched to from before the run cannot be in it, nor one branched to from far after it (a long
        // loop's head: the run could not end before the loop does): the run ends there and the label stays out.
        let entered_before = label_of(line).is_some_and(|l| {
            seen.get(l).copied().unwrap_or(0) > run.inside.get(l).copied().unwrap_or(0)
                || last.get(l).is_some_and(|&b| b > k + 4 * run_lines)
        });
        // What only the kernel or the function has (the dispatch packet, kernel parameters, trap and trace
        // buffers, its own parameters) stays in it, and so does what sets the values a piece makes for itself and
        // does not return (the code base, private segments, lane values, LDS bounds: the start of a kernel or
        // function).
        let foreign = [
            "kernarg",
            "packet",
            "trapbuf",
            "tracebuf",
            "%bx",
            "%by",
            "%bz",
            "%bsize",
            "[zi",
            "[zo",
            "[zc]",
            "[zp",
            "[codebase]",
            "%laneid",
            "%tid.x",
            "lds;",
            "%dynamic_smem_size",
            "add.u32 %ldsend, %ldsend, %ldsbase",
        ]
        .iter()
        .any(|w| line.contains(w));
        let barrier = line.contains("ret;")
            || line.contains("exit;")
            || line.contains("//@")
            || foreign
            || entered_before
            || (run.lines.is_empty() && label_of(line).is_some());
        if let Some(t) = branch_target(line) {
            *seen.entry(t).or_default() += 1;
        }
        if barrier {
            flush(&mut run, &mut out);
            out.push_str(line);
            out.push('\n');
            continue;
        }
        run.lines.push(line);
        temps(line, &mut named);
        for t in &named {
            let o = run.own.entry(*t).or_default();
            if *o == 0 {
                run.partial += 1;
            }
            *o += 1;
            if *o == all[t] {
                run.partial -= 1;
            }
        }
        if let Some(t) = branch_target(line) {
            let n = run.inside.entry(t).or_default();
            *n += 1;
            if run.defined.contains(t) && *n == refs[t] {
                run.entered -= 1;
            }
        }
        if let Some(l) = label_of(line) {
            run.defined.insert(l);
            if run.inside.get(l).copied().unwrap_or(0) != refs.get(l).copied().unwrap_or(0) {
                run.entered += 1;
            }
        }
        for c in line.bytes() {
            run.depth += (c == b'{') as i64 - (c == b'}') as i64;
            run.unbalanced |= run.depth < 0;
        }
    }
    flush(&mut run, &mut out);
    (out, pieces)
}

/// A piece of a function (`split_runs`) named `name`: `text`, run on the state `regs` from and back to its
/// parameters (`regs` holds EXEC), with the code base, private segments, lane values and exec predicates made as
/// a called function makes them, and the temporaries the function has (`em`'s counts). With `exits`, `text` branches to ZX1 ..
/// ZX<exits> to leave, and the word after the state says which it took (0: none, run to its end).
fn piece(name: &str, regs: &[Reg], text: &str, exits: usize, em: &Em) -> String {
    let bytes = state_bytes(regs.len());
    let out = if exits > 0 { bytes + 16 } else { bytes };
    let mut o = format!(
        ".func (.param .align 16 .b8 zo[{out}]) {name}(.param .align 16 .b8 zi[{bytes}], .param .b64 zc, .param .b64 zp0, .param .b64 zp1)\n{{\n"
    );
    o.push_str("\t.reg .b32 %s<128>;\n\t.reg .pred %scc;\n");
    o.push_str("\t.reg .b32 %lane, %lmask, %lmasklt, %wave, %ldsbase, %ldsend, %sccw, %zx;\n");
    o.push_str("\t.reg .b64 %codebase, %zpg;\n\t.reg .pred %ex<2>;\n");
    let vregs: BTreeSet<u16> = regs.iter().filter_map(|r| if let Reg::V(n, _) = r { Some(*n) } else { None }).collect();
    for n in vregs {
        let names: Vec<String> = (0..em.halves).map(|h| format!("%v{n}_{h}")).collect();
        let _ = writeln!(o, "\t.reg .b32 {};", names.join(", "));
    }
    let _ = writeln!(
        o,
        "\t.reg .b32 %t<{}>;\n\t.reg .b64 %d<{}>;\n\t.reg .pred %p<{}>;\n\t.reg .b64 %priv<{}>;",
        em.t32.max(1),
        em.t64.max(1),
        em.tp.max(1),
        em.halves
    );
    o.push_str(&move_state(regs, "zi", true));
    o.push_str("\tld.param.u64 %codebase, [zc];\n");
    for h in 0..em.halves {
        let _ = writeln!(o, "\tld.param.u64 %priv{h}, [zp{h}];\n\tcvta.to.local.u64 %priv{h}, %priv{h};");
    }
    o.push_str("\tmov.u32 %lane, %laneid;\n\tshl.b32 %lmask, 1, %lane;\n\tsub.u32 %lmasklt, %lmask, 1;\n");
    o.push_str("\tmov.u32 %wave, %tid.x;\n\tshr.u32 %wave, %wave, 5;\n\tmov.u32 %ldsbase, lds;\n");
    o.push_str("\tmov.u32 %ldsend, %dynamic_smem_size;\n\tadd.u32 %ldsend, %ldsend, %ldsbase;\n");
    for h in 0..em.halves {
        let e = zlocm_isa::gfx9::EXEC as usize + h;
        let _ = writeln!(o, "\tand.b32 %zx, %s{e}, %lmask;\n\tsetp.ne.b32 %ex{h}, %zx, 0;");
    }
    o.push_str(text);
    if exits > 0 {
        o.push_str("\tmov.b32 %zx, 0;\n\tbra.uni ZEND;\n");
        for k in 1..=exits {
            let _ = writeln!(o, "ZX{k}:\n\tmov.b32 %zx, {k};\n\tbra.uni ZEND;");
        }
        o.push_str("ZEND:\n");
    }
    o.push_str(&move_state(regs, "zo", false));
    if exits > 0 {
        let _ = writeln!(o, "\tst.param.b32 [zo+{bytes}], %zx;");
    }
    o.push_str("\tret;\n}\n");
    o
}

/// The `s_cbranch_execz`s of `insts` (in order) whose skip changes nothing: every instruction they jump over, run
/// with no lane active, writes nothing. These are vector instructions (bar those that write a scalar register, or
/// a lane whatever the mask, and matrix ones) and vector memory accesses, which take the mask lane by lane, and waits. Translated as
/// nothing, they spare ptxas a block each: its time and memory grow with the blocks of a function.
fn needless_skips(insts: &[Inst]) -> BTreeSet<u32> {
    use zlocm_isa::gfx9::Format;
    let at: std::collections::HashMap<u32, usize> = insts.iter().enumerate().map(|(k, i)| (i.offset, k)).collect();
    let inert = |i: &Inst| {
        let vector = matches!(i.format, Format::Vop1 | Format::Vop2 | Format::Vop3 | Format::Vop3p)
            && matches!(i.dst, Operand::V(_))
            && i.sdst == Operand::None
            && i.dual.is_none()
            && !matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32" | "v_writelane_b32")
            && !["v_mfma", "v_smfmac", "v_wmma", "v_swmmac", "v_permlane"].iter().any(|p| i.name.starts_with(p));
        let memory = matches!(i.format, Format::Flat | Format::Global | Format::Scratch | Format::Mubuf | Format::Ds)
            && !["ds_gws", "ds_append", "ds_consume", "ds_ordered"].iter().any(|p| i.name.starts_with(p));
        vector || memory || matches!(i.name, "s_nop" | "s_waitcnt")
    };
    let mut out = BTreeSet::new();
    for (k, i) in insts.iter().enumerate() {
        if i.name != "s_cbranch_execz" {
            continue;
        }
        let Some(&t) = at.get(&i.target()) else { continue };
        let between = insts.get(k + 1..t).unwrap_or_default();
        let contiguous = between.windows(2).all(|w| w[0].offset + w[0].len == w[1].offset)
            && insts.get(k + 1).is_none_or(|n| n.offset == i.offset + i.len);
        if t > k && contiguous && between.iter().all(inert) {
            out.insert(i.offset);
        }
    }
    out
}

/// A register of the translation's state: SGPR, VGPR half, or SCC.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Reg {
    S(u8),
    V(u16, u8),
    Scc,
}

impl Reg {
    /// The PTX register holding it as 32 bits (SCC through `%sccw`).
    fn name(self) -> String {
        match self {
            Reg::S(n) => format!("%s{n}"),
            Reg::V(n, h) => format!("%v{n}_{h}"),
            Reg::Scc => "%sccw".into(),
        }
    }
}

/// The state registers PTX `text` names.
fn registers(text: &str) -> BTreeSet<Reg> {
    let mut out = BTreeSet::new();
    let b = text.as_bytes();
    let num = |at: usize| {
        let end = (at..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
        (text[at..end].parse::<u32>().ok(), end)
    };
    let mut i = 0;
    while let Some(k) = text[i..].find('%') {
        let at = i + k + 1;
        i = at;
        match b.get(at) {
            Some(b's') if b.get(at + 1).is_some_and(u8::is_ascii_digit) => {
                if let (Some(n), _) = num(at + 1) {
                    out.insert(Reg::S(n as u8));
                }
            }
            Some(b's') if text[at..].starts_with("scc") => {
                out.insert(Reg::Scc);
            }
            Some(b'v') => {
                if let (Some(n), end) = num(at + 1)
                    && b.get(end) == Some(&b'_')
                    && let (Some(h), _) = num(end + 1)
                {
                    out.insert(Reg::V(n as u16, h as u8));
                }
            }
            _ => {}
        }
    }
    out
}

/// Bytes of a state parameter holding `n` registers.
fn state_bytes(n: usize) -> usize {
    (4 * n).next_multiple_of(16).max(16)
}

/// PTX moving the registers `regs` from (`load`) or to the state parameter `param`, four at a time.
fn move_state(regs: &[Reg], param: &str, load: bool) -> String {
    let mut o = String::new();
    if !load && regs.contains(&Reg::Scc) {
        o.push_str("\tselp.b32 %sccw, 1, 0, %scc;\n");
    }
    let names: Vec<String> = regs.iter().map(|r| r.name()).collect();
    let mut at = 0;
    while at < names.len() {
        let n = match names.len() - at {
            1 => 1,
            2 | 3 => 2,
            _ => 4,
        };
        let v = if n == 1 { String::new() } else { format!(".v{n}") };
        let list = if n == 1 { names[at].clone() } else { format!("{{{}}}", names[at..at + n].join(", ")) };
        if load {
            let _ = writeln!(o, "\tld.param{v}.b32 {list}, [{param}+{}];", 4 * at);
        } else {
            let _ = writeln!(o, "\tst.param{v}.b32 [{param}+{}], {list};", 4 * at);
        }
        at += n;
    }
    if load && regs.contains(&Reg::Scc) {
        o.push_str("\tsetp.ne.b32 %scc, %sccw, 0;\n");
    }
    o
}

/// A call of the function `callee` (`zlocm_f<address>`, or a piece), whose state is `regs`: the state goes in and comes back, with the code base and
/// the private segments of the `halves` lanes (generic addresses; with one, it is passed for both). With `exit`,
/// the callee (a piece) returns the exit it took after its state, into `%zxc`.
fn call_sequence(callee: &str, regs: &[Reg], halves: usize, exit: bool) -> String {
    // Names apart from the calling function's own parameters (zi, zo, zc, zp0, zp1), which PTX does not let a
    // block's shadow.
    let bytes = state_bytes(regs.len());
    let out = if exit { bytes + 16 } else { bytes };
    let mut o = format!(
        "\t{{\n\t.param .align 16 .b8 ci[{bytes}];\n\t.param .align 16 .b8 co[{out}];\n\t.param .b64 cc;\n\t.param .b64 cp0;\n\t.param .b64 cp1;\n"
    );
    o.push_str(&move_state(regs, "ci", false));
    o.push_str("\tst.param.b64 [cc], %codebase;\n");
    let _ = write!(
        o,
        "\tcvta.local.u64 %zpg, %priv0;\n\tst.param.b64 [cp0], %zpg;\n\tcvta.local.u64 %zpg, %priv{};\n\tst.param.b64 [cp1], %zpg;\n",
        halves - 1
    );
    let _ = writeln!(o, "\tcall.uni (co), {callee}, (ci, cc, cp0, cp1);");
    o.push_str(&move_state(regs, "co", true));
    if exit {
        let _ = writeln!(o, "\tld.param.b32 %zxc, [co+{bytes}];");
    }
    o.push_str("\t}\n");
    o
}

/// The code of a kernel or function: what is reachable from its entry, following branches and the jumps of
/// `s_setpc_b64` to addresses the code computes. Calls (`s_swappc_b64`) are to other functions; `s_call_b64` in a
/// kernel is to a subroutine of the kernel's own code (as hand-written kernels use it, MIOpen's), elsewhere to a
/// function.
struct Unit {
    entry: u32,
    insts: Vec<Inst>,
    /// Target of each `s_setpc_b64` (by its address) to a known address: a jump in the unit.
    jumps: std::collections::BTreeMap<u32, u32>,
    /// Callees of each `s_swappc_b64` (by its address): one, or the functions a call through a register whose
    /// value the code chooses at run time may go to.
    calls: std::collections::BTreeMap<u32, Vec<u32>>,
    /// Target of each `s_call_b64` (by its address) to a subroutine in the unit.
    local_calls: std::collections::BTreeMap<u32, u32>,
    /// `s_setpc_b64`s and `s_swappc_b64`s the code never reaches: the dead arm of a Tensile long branch.
    dead: BTreeSet<u32>,
    /// Where the kernel's other `s_setpc_b64`s may go, when it has any: the return addresses of its subroutine
    /// calls and the addresses its code computes from `s_getpc_b64`.
    indirect: BTreeSet<u32>,
}

/// The addresses `insts` compute from `s_getpc_b64` and constants, as far as each sequence goes, that are in the
/// image's code.
fn computed(insts: &[&Inst], image: &Image) -> BTreeSet<u32> {
    let in_code = |t: u32| image.segments.iter().any(|(a, d)| *a <= t as u64 && (t as u64) < a + d.len() as u64);
    let mut out = BTreeSet::new();
    for (j, i) in insts.iter().enumerate() {
        let Operand::S(pair) = i.dst else { continue };
        if i.name != "s_getpc_b64" {
            continue;
        }
        let mut k = j + 1;
        while k < insts.len()
            && !gfx9::is_branch(insts[k])
            && matches!(insts[k].dst, Operand::S(d) if d == pair || d == pair + 1)
        {
            k += 1;
        }
        if let Some(t) = callee(insts, k, pair, image)
            && t != i.offset + 4
            && in_code(t)
        {
            out.insert(t);
        }
    }
    out
}

/// Every address the code computes into `s[pair:pair+1]` from `s_getpc_b64` and the arithmetic after it (up to
/// the next branch or use of the pair), that is in the image's code: where a call through the pair may go when
/// the code picks the address at run time (as Tensile picks its activation function).
fn pair_definitions(insts: &[&Inst], pair: u8, image: &Image) -> BTreeSet<u32> {
    let in_code = |t: u32| image.segments.iter().any(|(a, d)| *a <= t as u64 && (t as u64) < a + d.len() as u64);
    let mut out = BTreeSet::new();
    for (j, i) in insts.iter().enumerate() {
        if i.name != "s_getpc_b64" || i.dst != Operand::S(pair) {
            continue;
        }
        let uses = |k: usize| insts[k].src.contains(&Operand::S(pair)) && !writes_pair(insts[k], pair);
        let Some(end) = (j + 1..insts.len().min(j + 32)).find(|&k| gfx9::is_branch(insts[k]) || uses(k)) else {
            continue;
        };
        if let Some(Path::To(t)) = trace(insts, end, pair, image, false)
            && t != i.offset + 4
            && in_code(t)
        {
            out.insert(t);
        }
    }
    out
}

/// The address in `s[pair:pair+1]` when the function writes the pair only once, with `s_getpc_b64` and the
/// arithmetic right after it: then every use reads that value (calls preserve the registers, callee-saved), even
/// one reached through branches, as the second of two calls through the same register is.
fn only_definition(insts: &[&Inst], pair: u8, image: &Image) -> Option<u32> {
    let mut writers = insts.iter().enumerate().filter(|(_, i)| writes_pair(i, pair)).map(|(j, _)| j);
    let first = writers.next()?;
    if insts[first].name != "s_getpc_b64" || insts[first].dst != Operand::S(pair) {
        return None;
    }
    let mut end = first + 1;
    while end < insts.len()
        && !gfx9::is_branch(insts[end])
        && matches!(insts[end].dst, Operand::S(d) if d == pair || d == pair + 1)
    {
        end += 1;
    }
    if writers.any(|j| j >= end) {
        return None;
    }
    callee(insts, end, pair, image)
}

/// Whether `i` writes `s[pair]` or `s[pair+1]`.
fn writes_pair(i: &Inst, pair: u8) -> bool {
    [i.dst, i.sdst].iter().any(|o| {
        let Operand::S(d) = *o else { return false };
        let width = if i.name.starts_with('v') { 2 } else { sgpr_width(i.name) };
        d < pair + 2 && pair < d + width
    })
}

/// The scalar registers a scalar instruction's destination spans, by its name.
fn sgpr_width(name: &str) -> u8 {
    if name.contains("x16") {
        16
    } else if name.contains("x8") {
        8
    } else if name.contains("x4") {
        4
    } else if name.contains("64") || name.contains("x2") {
        2
    } else {
        1
    }
}

/// The unit at `entry`; `kernel` when it is the kernel's (whose code is all there is in an image without
/// segments).
fn unit(image: &Image, entry: u32, kernel: Option<&Kernel>, family: Family) -> Result<Unit> {
    let first = match kernel {
        Some(k) if image.segments.is_empty() => decode(k.entry, &k.code, family)?,
        _ => reachable(image, entry, family)?,
    };
    let mut code: std::collections::BTreeMap<u32, Inst> = first.into_iter().map(|i| (i.offset, i)).collect();
    let (mut jumps, mut calls) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    let (mut local_calls, mut indirect) = (std::collections::BTreeMap::new(), BTreeSet::new());
    let (mut unknown, mut dead) = (BTreeSet::new(), BTreeSet::new());
    loop {
        let insts: Vec<&Inst> = code.values().collect();
        let mut new = Vec::new();
        for (at, i) in insts.iter().enumerate() {
            if (i.name != "s_swappc_b64" && i.name != "s_setpc_b64" && i.name != "s_call_b64")
                || jumps.contains_key(&i.offset)
                || calls.contains_key(&i.offset)
                || local_calls.contains_key(&i.offset)
                || unknown.contains(&i.offset)
                || dead.contains(&i.offset)
            {
                continue;
            }
            if i.name == "s_call_b64" && kernel.is_some() {
                local_calls.insert(i.offset, i.target());
                indirect.insert(i.offset + i.len);
                if !code.contains_key(&i.target()) {
                    new.push(i.target());
                }
                continue;
            }
            if i.name == "s_call_b64" {
                calls.insert(i.offset, vec![i.target()]);
                continue;
            }
            let Operand::S(pair) = i.src[0] else { return unsupported(format!("{} source", i.name)) };
            if trace(&insts, at, pair, image, true) == Some(Path::Dead) {
                dead.insert(i.offset);
                continue;
            }
            match callee(&insts, at, pair, image).or_else(|| only_definition(&insts, pair, image)) {
                Some(t) if i.name == "s_swappc_b64" => {
                    calls.insert(i.offset, vec![t]);
                }
                Some(t) => {
                    jumps.insert(i.offset, t);
                    if !code.contains_key(&t) {
                        new.push(t);
                    }
                }
                // s_setpc_b64 to an address the code did not compute here is a function's return; a kernel has
                // nothing to return to.
                None if i.name == "s_setpc_b64" && kernel.is_none() => {}
                // In a kernel: to one of the addresses it computes elsewhere, or a subroutine's return.
                None if i.name == "s_setpc_b64" => {
                    unknown.insert(i.offset);
                }
                // A call through a register the code sets to one of several functions.
                None => {
                    let jumped: BTreeSet<u32> = jumps.values().copied().collect();
                    let targets: Vec<u32> =
                        pair_definitions(&insts, pair, image).into_iter().filter(|t| !jumped.contains(t)).collect();
                    if targets.is_empty() {
                        return unsupported(format!("call target not known (at {:#x})", i.offset));
                    }
                    calls.insert(i.offset, targets);
                }
            }
        }
        if !unknown.is_empty() {
            indirect.extend(computed(&insts, image));
            new.extend(indirect.iter().filter(|t| !code.contains_key(t)));
        }
        if new.is_empty() {
            break;
        }
        for t in new {
            for i in reachable(image, t, family)? {
                code.entry(i.offset).or_insert(i);
            }
        }
    }
    if unknown.is_empty() {
        indirect.clear();
    } else if indirect.is_empty() {
        return unsupported(format!("jump target not known (at {:#x})", unknown.first().unwrap()));
    }
    Ok(Unit { entry, insts: code.into_values().collect(), jumps, calls, local_calls, dead, indirect })
}

/// What the module's functions share: the declarations they need.
#[derive(Default)]
struct Shared {
    traces: Vec<String>,
    trace_values: usize,
    uses_trap_print: bool,
    uses_two_by_pi: bool,
    /// The kernel has named barriers, whose state is `gfx12::NAMED`.
    uses_named_barriers: bool,
    uses_unaligned: bool,
    uses_scratch: bool,
    helpers: std::collections::BTreeMap<String, Helper>,
    /// Kernel parameters past 4352 bytes, which take PTX 8.1.
    large_params: bool,
}

impl Shared {
    /// The PTX module: declarations, then the functions, then the entry.
    fn module(&self, sm: u32, protos: &str, funcs: &str, entry: &str) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "// Generated by zlocm from an AMD GPU kernel.");
        // 8.0 unless the parameters need 8.1: changing the version changes every kernel's PTX, and so its cache key.
        let version = if self.large_params { "8.1" } else { "8.0" };
        let _ = writeln!(o, ".version {version}\n.target sm_{sm}\n.address_size 64\n");
        let _ = writeln!(o, ".extern .shared .align 16 .b8 lds[];\n");
        if self.uses_named_barriers {
            let _ = writeln!(o, ".shared .align 4 .u32 zlocm_nbar[{}];\n", gfx12::NAMED_WORDS);
        }
        if self.uses_two_by_pi {
            let words: Vec<String> = TWO_BY_PI.iter().map(|w| format!("{w:#x}")).collect();
            let _ = writeln!(o, ".const .align 4 .u32 zlocm_two_by_pi[{}] = {{{}}};\n", words.len(), words.join(","));
        }
        if self.uses_trap_print || !self.traces.is_empty() {
            let _ = writeln!(o, ".extern .func (.param .b32 r) vprintf (.param .b64 f, .param .b64 v);");
        }
        for (k, fmt) in self.traces.iter().enumerate() {
            let bytes: Vec<String> = fmt.bytes().chain([0]).map(|b| b.to_string()).collect();
            let _ = writeln!(o, ".global .align 1 .b8 tracefmt{k}[{}] = {{{}}};", bytes.len(), bytes.join(","));
        }
        if self.uses_trap_print {
            let mut fmt = String::from("zlocm: kernel trap at %#x (workgroup %u, wave %u); s0-s23:");
            fmt.push_str(&" %08x".repeat(TRAP_SGPRS));
            fmt.push('\n');
            let bytes: Vec<String> = fmt.bytes().chain([0]).map(|b| b.to_string()).collect();
            let _ = writeln!(o, ".global .align 1 .b8 trapfmt[{}] = {{{}}};\n", bytes.len(), bytes.join(","));
        }
        if self.uses_unaligned {
            o.push_str(UNALIGNED);
        }
        for f in self.helpers.values() {
            o.push_str(&f.text);
        }
        o.push_str(protos);
        o.push_str(funcs);
        o.push_str(entry);
        o
    }
}

/// Whether PTX `text` writes the exec mask (`%s126`, `%s127`): its first operand, the destination, in some line.
fn writes_exec(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start();
        let l = if l.starts_with('@') { l.split_once(' ').map_or("", |x| x.1) } else { l };
        let Some((_, ops)) = l.split_once(' ') else { return false };
        let dst = if ops.starts_with('{') { ops.split('}').next() } else { ops.split(',').next() };
        dst.is_some_and(|d| d.contains("%s126") || d.contains("%s127"))
    })
}

/// The instruction at byte `at` of `code`, as the translator reads it: a GFX12 one in GFX9 terms where GFX9 has
/// the same instruction (`gfx12::lower`).
fn decode_one(code: &[u8], at: u32, family: Family) -> std::result::Result<Inst, zlocm_isa::gfx9::Error> {
    match family {
        Family::Gfx9 => zlocm_isa::gfx9::decode(code, at),
        Family::Gfx12 => zlocm_isa::gfx12::decode(code, at).map(gfx12::lower),
    }
}

/// The instructions of the code at virtual address `addr`, their offsets being addresses in the code object.
fn decode(addr: u64, code: &[u8], family: Family) -> Result<Vec<Inst>> {
    let mut insts = Vec::new();
    let mut at = 0;
    while (at as usize) < code.len() {
        let i = decode_one(code, at, family).map_err(Error::Decode)?;
        at += i.len;
        insts.push(i);
    }
    if insts.is_empty() {
        return unsupported(format!("no code at {addr:#x}"));
    }
    for i in &mut insts {
        i.offset += addr as u32;
    }
    Ok(insts)
}

/// The ZLOCM_TRACE points for kernel `name`: `[KERNEL_PART@]PC:REG,REG;...` (PC a code-object address in hex,
/// as llvm-objdump shows it; REG v<n>, s<n>, exec or vcc).
fn trace_points(name: &str) -> std::collections::HashMap<u32, Vec<String>> {
    let mut out = std::collections::HashMap::new();
    let Ok(spec) = std::env::var("ZLOCM_TRACE") else { return out };
    for point in spec.split(';').filter(|p| !p.is_empty()) {
        let (kernel, rest) = point.split_once('@').unwrap_or(("", point));
        let Some((pc, regs)) = rest.split_once(':') else { continue };
        let Ok(pc) = u32::from_str_radix(pc.trim_start_matches("0x"), 16) else { continue };
        if name.contains(kernel) {
            out.insert(pc, regs.split(',').map(str::to_string).collect());
        }
    }
    out
}

/// AGPR `n` is register `AGPR_BASE + n`: with no matrix unit they are just more vector registers.
pub const AGPR_BASE: u16 = 512;

fn agprs_as_vgprs(i: &Inst) -> Inst {
    let map = |o: Operand| match o {
        Operand::A(n) => Operand::V(AGPR_BASE + n),
        o => o,
    };
    let mut i = i.clone();
    i.dst = map(i.dst);
    i.sdst = map(i.sdst);
    i.src = i.src.map(map);
    i
}

/// The instructions reachable from the function entry `addr`, in address order, following branches and stopping
/// at returns, jumps and the end of the program: local functions have no symbol size to say where they end.
fn reachable(image: &Image, addr: u32, family: Family) -> Result<Vec<Inst>> {
    let addr = addr as u64;
    let (start, data) = image
        .segments
        .iter()
        .find(|(a, d)| *a <= addr && addr < a + d.len() as u64)
        .ok_or_else(|| Error::Unsupported(format!("no code at {addr:#x}")))?;
    // Offsets in the segment: a function's blocks need not all follow its entry.
    let code = &data[..];
    let mut found = std::collections::BTreeMap::new();
    let mut work = vec![(addr - start) as u32];
    while let Some(mut at) = work.pop() {
        while !found.contains_key(&at) {
            let i = match decode_one(code, at, family) {
                Ok(i) => i,
                // Padding at the end of the code after a path that does not return (s_trap): not reached.
                Err(zlocm_isa::gfx9::Error::Truncated { .. }) if !found.is_empty() => break,
                Err(e) => return Err(Error::Decode(e)),
            };
            if gfx9::is_branch(&i) {
                work.push(i.target());
            }
            let next = at + i.len;
            // A trap aborts the wave here.
            let stop = matches!(i.name, "s_endpgm" | "s_setpc_b64" | "s_branch" | "s_trap");
            found.insert(at, i);
            if stop {
                break;
            }
            at = next;
        }
    }
    Ok(found
        .into_values()
        .map(|mut i| {
            i.offset += *start as u32;
            i
        })
        .collect())
}

/// The code-object address that `insts[at]` (`s_swappc_b64` / `s_setpc_b64` of `s[pair:pair+1]`) jumps to, when
/// the code computed it from `s_getpc_b64` as compilers do: adding a PC-relative offset (a constant, or a register
/// set to one in between, as Tensile's long branches do), then maybe loading the address from the GOT. Calls in
/// between keep the registers (callee-saved), as compilers rely on when calling through them again.
fn callee(insts: &[&Inst], at: usize, pair: u8, image: &Image) -> Option<u32> {
    match trace(insts, at, pair, image, true)? {
        Path::To(t) => Some(t),
        Path::Dead => None,
    }
}

/// Where the sequence from `s_getpc_b64` to `insts[at]` leads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Path {
    /// To this address.
    To(u32),
    /// Nowhere: a branch before `insts[at]` that compares constants always leaves (the other arm of a Tensile long
    /// branch, which handles the offset's other sign).
    Dead,
}

/// The SCC of `s_cmp_<op>_<i32|u32>` on the constants `a` and `b`.
fn compare(name: &str, a: Option<u32>, b: Option<u32>) -> Option<bool> {
    let (a, b) = (a?, b?);
    let (op, ty) = name.strip_prefix("s_cmp_")?.split_once('_')?;
    let (x, y) = match ty {
        "i32" => (a as i32 as i64, b as i32 as i64),
        "u32" => (a as i64, b as i64),
        _ => return None,
    };
    Some(match op {
        "eq" => x == y,
        "lg" => x != y,
        "gt" => x > y,
        "ge" => x >= y,
        "lt" => x < y,
        "le" => x <= y,
        _ => return None,
    })
}

/// `callee`'s walk: the address, or that the code never reaches `insts[at]` this way. With `whole`, only when no
/// other path enters the sequence; without, the value the sequence itself computes.
fn trace(insts: &[&Inst], at: usize, pair: u8, image: &Image, whole: bool) -> Option<Path> {
    let start = (at.saturating_sub(512)..at)
        .rev()
        .find(|&j| insts[j].name == "s_getpc_b64" && insts[j].dst == Operand::S(pair))?;
    // The instructions in between run in order, every time: branches among them leave (their targets are
    // elsewhere) or skip forward over code that cannot reach `at` (Tensile's long branches pick the add or the
    // subtract of the offset so), and no other branch enters, but a loop's back edge from code that keeps the pair.
    let (first, last) = (insts[start].offset, insts[at].offset);
    let writes_pair = |i: &Inst| writes_pair(i, pair);
    let skip = |b: &Inst| first <= b.offset && b.offset < b.target() && b.target() <= last;
    let enters = |b: &Inst| {
        gfx9::is_branch(b)
            && !skip(b)
            && first < b.target()
            && b.target() <= last
            && (b.offset <= last || insts.iter().any(|i| last < i.offset && i.offset <= b.offset && writes_pair(i)))
    };
    if whole && insts.iter().any(|b| enters(b)) {
        return None;
    }
    let mut v = insts[start].offset as u64 + 4;
    let mut carry = 0;
    // Other scalar registers known to hold a constant.
    let mut known = std::collections::HashMap::<u8, u32>::new();
    // SCC, when a comparison of constants set it.
    let mut scc = None;
    let mut j = start + 1;
    while j < at {
        let i = insts[j];
        j += 1;
        if gfx9::is_branch(i) {
            let taken = match i.name {
                "s_cbranch_scc1" => scc,
                "s_cbranch_scc0" => scc.map(|c: bool| !c),
                _ => None,
            };
            if taken == Some(true) && !skip(i) {
                return Some(Path::Dead);
            }
            if skip(i) {
                // Skipped code that ends in a transfer of its own does not reach `at`: the path takes the branch.
                // Skipped code that falls through to the target is a second path, with values of its own.
                let to = insts.iter().position(|x| x.offset == i.target())?;
                let ends = |x: &&Inst| matches!(x.name, "s_branch" | "s_setpc_b64" | "s_endpgm");
                if !insts[j..to].iter().any(ends) {
                    return None;
                }
                j = to;
            }
            continue;
        }
        let konst = |o: Operand| match o {
            Operand::Lit(x) => Some(x),
            Operand::Int(x) => Some(x as u32),
            Operand::S(r) => known.get(&r).copied(),
            _ => None,
        };
        if let Some(c) = compare(i.name, konst(i.src[0]), konst(i.src[1])) {
            scc = Some(c);
        } else if i.name.starts_with("s_") && !matches!(i.name, "s_mov_b32" | "s_mov_b64" | "s_movk_i32" | "s_nop") {
            scc = None;
        }
        let Operand::S(d) = i.dst else { continue };
        let width = sgpr_width(i.name);
        if d + width <= pair || d >= pair + 2 {
            let value = match (i.name, konst(i.src[0]), konst(i.src[1])) {
                ("s_mov_b32", Some(a), _) => Some(a),
                ("s_movk_i32", ..) => Some(i.imm as u32),
                ("s_add_i32" | "s_add_u32", Some(a), Some(b)) => Some(a.wrapping_add(b)),
                ("s_sub_i32" | "s_sub_u32", Some(a), Some(b)) => Some(a.wrapping_sub(b)),
                ("s_mul_i32", Some(a), Some(b)) => Some(a.wrapping_mul(b)),
                ("s_lshl_b32", Some(a), Some(b)) => Some(a << (b & 31)),
                ("s_abs_i32", Some(a), _) => Some((a as i32).unsigned_abs()),
                _ => None,
            };
            for r in d..d + width {
                known.remove(&r);
            }
            if let (Some(x), 1) = (value, width) {
                known.insert(d, x);
            }
            continue;
        }
        let other = |i: &Inst, r: u8| {
            if i.src[0] == Operand::S(r) {
                konst(i.src[1])
            } else if i.src[1] == Operand::S(r) {
                konst(i.src[0])
            } else {
                None
            }
        };
        match i.name {
            "s_add_u32" if d == pair => {
                let (lo, c) = (v as u32).overflowing_add(other(i, pair)?);
                v = v & !0xFFFF_FFFF | lo as u64;
                carry = c as u32;
            }
            "s_addc_u32" if d == pair + 1 => {
                let hi = ((v >> 32) as u32).wrapping_add(other(i, pair + 1)?).wrapping_add(carry);
                v = v & 0xFFFF_FFFF | (hi as u64) << 32;
            }
            // GFX12's 64-bit add of a 64-bit literal.
            "s_add_nc_u64" if d == pair && i.src[0] == Operand::S(pair) => {
                let Operand::Lit64(x) = i.src[1] else { return None };
                v = v.wrapping_add(x);
            }
            "s_sub_u32" if d == pair && i.src[0] == Operand::S(pair) => {
                let (lo, b) = (v as u32).overflowing_sub(konst(i.src[1])?);
                v = v & !0xFFFF_FFFF | lo as u64;
                carry = b as u32;
            }
            "s_subb_u32" if d == pair + 1 && i.src[0] == Operand::S(pair + 1) => {
                let hi = ((v >> 32) as u32).wrapping_sub(konst(i.src[1])?).wrapping_sub(carry);
                v = v & 0xFFFF_FFFF | (hi as u64) << 32;
            }
            "s_load_dwordx2" if d == pair && i.src[0] == Operand::S(pair) && i.src[1] == Operand::None => {
                let got = v.wrapping_add(i.imm as i64 as u64);
                v = image.relative.iter().find(|r| r.0 == got)?.1 as u64;
            }
            _ => return None,
        }
    }
    u32::try_from(v).ok().map(Path::To)
}

/// A PTX function `Em::outline` made: how many values it returns, whether it takes `%ldsend` and exec after its
/// arguments, and its text.
#[derive(Clone)]
pub(crate) struct Helper {
    results: usize,
    ldsend: bool,
    exec: bool,
    text: String,
}

/// A predicated 32-bit move `@p mov.b32 x, y` as the select `selp.b32 x, y, x, p`, which writes `x` whatever `p`:
/// ptxas takes much longer over code whose registers are written under predicates (a third of the time for
/// kernels of tens of thousands of instructions), and every masked vector write is one. None for other lines.
fn unpredicated(l: &str) -> Option<String> {
    let (pred, rest) = l.strip_prefix('@')?.split_once(' ')?;
    let (x, y) = rest.strip_prefix("mov.b32 ")?.split_once(", ")?;
    if y.contains(['{', '[', ' ']) || x.contains(['{', ' ']) {
        return None;
    }
    Some(match pred.strip_prefix('!') {
        Some(p) => format!("selp.b32 {x}, {x}, {y}, {p}"),
        None => format!("selp.b32 {x}, {y}, {x}, {pred}"),
    })
}

/// Moves (`op` "ld" or "st") between the 32-bit registers `regs` and the parameter array `array`, four at a time.
fn params(op: &str, array: &str, regs: &[String]) -> String {
    let mut o = String::new();
    let mut at = 0;
    for chunk in regs.chunks(4) {
        for part in if chunk.len() == 3 { chunk.chunks(2).collect() } else { vec![chunk] } {
            let list = part.join(", ");
            let (v, regs) = match part.len() {
                1 => (String::new(), list),
                n => (format!(".v{n}"), format!("{{{list}}}")),
            };
            if op == "ld" {
                let _ = writeln!(o, "\tld.param{v}.b32 {regs}, [{array}+{at}];");
            } else {
                let _ = writeln!(o, "\tst.param{v}.b32 [{array}+{at}], {regs};");
            }
            at += 4 * part.len();
        }
    }
    o
}

/// PTX text under construction, with its temporaries.
pub(crate) struct Em {
    pub body: String,
    /// Lanes per thread: 2 for wave64, 1 for wave32.
    pub halves: usize,
    /// The instruction encodings translated.
    pub family: Family,
    t32: u32,
    t64: u32,
    tp: u32,
    vregs: BTreeSet<u16>,
    pub targets: BTreeSet<u32>,
    /// Vector register writes of the instruction being translated, made when it is done.
    pub pending: Vec<String>,
    /// Target of each `s_setpc_b64` (by its address) that jumps to a known address in the function.
    pub jumps: std::collections::BTreeMap<u32, u32>,
    /// Callee of each `s_swappc_b64` (by its address).
    pub calls: std::collections::BTreeMap<u32, Vec<u32>>,
    /// Target of each `s_call_b64` (by its address) to a subroutine of the kernel.
    pub local_calls: std::collections::BTreeMap<u32, u32>,
    /// Calls and jumps the code never reaches (`Unit::dead`): traps.
    pub dead: BTreeSet<u32>,
    /// Where the kernel's `s_setpc_b64`s to addresses not known at the instruction may go.
    pub indirect: Vec<u32>,
    /// Whether this is a called function (a PTX `.func`), not the kernel.
    pub func: bool,
    /// Whether this function prints ZLOCM_TRACE points.
    uses_tracebuf: bool,
    pub uses_lds: bool,
    pub uses_scratch: bool,
    pub uses_trap_print: bool,
    /// Whether the byte-by-byte functions for unaligned accesses are called.
    pub uses_unaligned: bool,
    /// printf formats of the ZLOCM_TRACE points, and the most values one prints.
    traces: Vec<String>,
    trace_values: usize,
    pub uses_two_by_pi: bool,
    /// CUDA threads in the largest workgroup the kernel allows.
    pub max_threads: u32,
    /// The VGPRs the kernel allocates (all 256 in a function).
    pub vgprs: u16,
    /// The operands `s_set_gpr_idx_on` indexes until `s_set_gpr_idx_off`.
    pub gpr_idx: Option<u8>,
    /// GFX12's VGPR MSBs (`s_set_vgpr_msb`): bits 8-9 of the VGPR numbers of src0 (bits 1:0), src1 (3:2), src2
    /// (5:4) and the destination (7:6) of the instructions that follow. The compiler zeroes them at the end of
    /// each block, so they hold in address order.
    pub vgpr_msb: u8,
    /// PTX functions the code calls that are not translated code (`Em::outline`), by name: how many values each
    /// returns, and its text.
    pub helpers: std::collections::BTreeMap<String, Helper>,
}

impl Em {
    /// Prints, for each active lane, the registers `regs` (`v5`, `s10`, `exec`, `vcc`) before the instruction at
    /// `pc` runs: the ZLOCM_TRACE debugging aid.
    fn trace(&mut self, pc: u32, regs: &[&str]) {
        let k = self.traces.len();
        let mut fmt = format!("zlocm trace {pc:#x} wg %u wave %u lane %u:");
        for r in regs {
            let _ = write!(fmt, " {r}=%08x");
        }
        fmt.push('\n');
        self.traces.push(fmt);
        self.trace_values = self.trace_values.max(regs.len());
        for h in 0..self.halves {
            let (e, skip, t, fa, va) = (self.exec(h), format!("Z{pc}_{h}_{k}"), self.t(), self.d(), self.d());
            self.line(format!("@!{e} bra {skip}"));
            self.line(format!("mov.u32 {t}, %ctaid.x; st.local.u32 [tracebuf+0], {t}; st.local.u32 [tracebuf+4], %wave; add.u32 {t}, %lane, {}; st.local.u32 [tracebuf+8], {t}", 32 * h));
            for (n, r) in regs.iter().enumerate() {
                let v = match *r {
                    "exec" => format!("%s{}", 126 + h),
                    "vcc" => format!("%s{}", 106 + h),
                    r if r.starts_with('v') => r[1..].parse().map(|n| self.v(n, h)).unwrap_or_else(|_| "0".into()),
                    r if r.starts_with('s') => format!("%s{}", r[1..].parse::<u32>().unwrap_or(0).min(127)),
                    _ => "0".into(),
                };
                self.line(format!("mov.b32 {t}, {v}; st.local.u32 [tracebuf+{}], {t}", 12 + 4 * n));
            }
            self.line(format!("mov.u64 {fa}, tracefmt{k}; cvta.global.u64 {fa}, {fa}; mov.u64 {va}, tracebuf; cvta.local.u64 {va}, {va}"));
            self.line(format!("{{ .param .b64 f; .param .b64 v; .param .b32 r; st.param.b64 [f], {fa}; st.param.b64 [v], {va}; call.uni (r), vprintf, (f, v); }}"));
            let _ = writeln!(self.body, "{skip}:");
        }
    }

    /// Makes the pending vector register writes.
    pub fn commit(&mut self) {
        for w in std::mem::take(&mut self.pending) {
            self.line(w);
        }
    }

    fn new(halves: usize) -> Self {
        Em {
            body: String::new(),
            halves,
            family: Family::Gfx9,
            t32: 0,
            t64: 0,
            tp: 0,
            vregs: BTreeSet::new(),
            targets: BTreeSet::new(),
            pending: Vec::new(),
            jumps: Default::default(),
            calls: Default::default(),
            local_calls: Default::default(),
            dead: Default::default(),
            indirect: Vec::new(),
            func: false,
            uses_tracebuf: false,
            uses_lds: false,
            uses_scratch: false,
            uses_trap_print: false,
            uses_unaligned: false,
            traces: Vec::new(),
            trace_values: 0,
            uses_two_by_pi: false,
            max_threads: 1024,
            vgprs: 256,
            gpr_idx: None,
            vgpr_msb: 0,
            helpers: Default::default(),
        }
    }

    /// Calls the module's PTX function `name` with the 32-bit values `args`, returning (in new temporaries) the
    /// values it returns; the first call makes the function, of the code `body` emits into a function whose
    /// registers `%v<j>_0` hold `args`, returning what `body` returns. In it `%lane` and `%ldsend` are this code's,
    /// and `%ex0` is `exec` (true when None). With `guarded` only the threads `exec` holds call it (so `%ex0` is
    /// true in it) and the values are written only in theirs; a function that trades values between threads is
    /// called by all. Code written once and called from many places keeps kernels small enough for ptxas: what is
    /// the same at each place goes in `name`.
    pub fn outline(
        &mut self,
        name: &str,
        args: &[String],
        exec: Option<&str>,
        guarded: bool,
        body: impl FnOnce(&mut Em) -> Result<Vec<String>>,
    ) -> Result<Vec<String>> {
        if !self.helpers.contains_key(name) {
            let mut sub = Em::new(1);
            sub.family = self.family;
            sub.max_threads = self.max_threads;
            let values = body(&mut sub)?;
            let ldsend = sub.body.contains("%ldsend");
            let exec = !guarded && exec.is_some() && sub.body.contains("%ex0");
            let inputs: Vec<String> = (0..args.len())
                .map(|j| format!("%v{j}_0"))
                .chain(ldsend.then(|| "%ldsend".to_string()))
                .chain(exec.then(|| "%sccw".to_string()))
                .collect();
            let mut o = format!(
                ".func (.param .align 16 .b8 zhr[{}]) {name}(.param .align 16 .b8 zha[{}])\n{{\n",
                4 * values.len().max(1),
                4 * inputs.len().max(1)
            );
            o.push_str("\t.reg .b32 %lane, %ldsend, %sccw;\n\t.reg .pred %ex0;\n");
            for v in (0..args.len() as u16).chain(sub.vregs.iter().copied()).collect::<BTreeSet<_>>() {
                o.push_str(&format!("\t.reg .b32 %v{v}_0;\n"));
            }
            o.push_str(&format!(
                "\t.reg .b32 %t<{}>;\n\t.reg .b64 %d<{}>;\n\t.reg .pred %p<{}>;\n\tmov.u32 %lane, %laneid;\n",
                sub.t32.max(1),
                sub.t64.max(1),
                sub.tp.max(1)
            ));
            o.push_str(&params("ld", "zha", &inputs));
            o.push_str(if exec { "\tsetp.ne.u32 %ex0, %sccw, 0;\n" } else { "\tsetp.eq.u32 %ex0, 0, 0;\n" });
            o.push_str(&sub.body);
            o.push_str(&params("st", "zhr", &values));
            o.push_str("\tret;\n}\n");
            self.uses_unaligned |= sub.uses_unaligned;
            self.uses_lds |= sub.uses_lds;
            self.helpers.append(&mut sub.helpers);
            self.helpers.insert(name.to_string(), Helper { results: values.len(), ldsend, exec, text: o });
        }
        let h = &self.helpers[name];
        let (results, ldsend, pass_exec) = (h.results, h.ldsend, h.exec);
        let mut inputs = args.to_vec();
        if ldsend {
            inputs.push("%ldsend".into());
        }
        if pass_exec {
            let w = self.t();
            self.line(format!("selp.b32 {w}, 1, 0, {}", exec.unwrap_or("1")));
            inputs.push(w);
        }
        let mut call = format!(
            "{{ .param .align 16 .b8 zca[{}]; .param .align 16 .b8 zcr[{}]; ",
            4 * inputs.len().max(1),
            4 * results.max(1)
        );
        call.push_str(&params("st", "zca", &inputs));
        let out: Vec<String> = (0..results).map(|_| self.t()).collect();
        let (pred, uni) = match exec {
            Some(e) if guarded => (format!("@{e} "), ""),
            _ => (String::new(), ".uni"),
        };
        call.push_str(&format!("{pred}call{uni} (zcr), {name}, (zca); "));
        call.push_str(&params("ld", "zcr", &out));
        call.push('}');
        self.line(call);
        Ok(out)
    }

    pub fn line(&mut self, s: impl AsRef<str>) {
        for l in s.as_ref().split(';').map(str::trim).filter(|l| !l.is_empty()) {
            self.body.push('\t');
            match unpredicated(l) {
                Some(l) => self.body.push_str(&l),
                None => self.body.push_str(l),
            }
            self.body.push_str(if l == "}" { "\n" } else { ";\n" });
        }
    }
    pub fn t(&mut self) -> String {
        self.t32 += 1;
        format!("%t{}", self.t32 - 1)
    }
    pub fn d(&mut self) -> String {
        self.t64 += 1;
        format!("%d{}", self.t64 - 1)
    }
    pub fn p(&mut self) -> String {
        self.tp += 1;
        format!("%p{}", self.tp - 1)
    }
    pub fn v(&mut self, n: u16, h: usize) -> String {
        self.vregs.insert(n);
        format!("%v{n}_{h}")
    }

    /// Whether half `h`'s lane of this thread is active.
    pub fn exec(&mut self, h: usize) -> String {
        self.bit(zlocm_isa::gfx9::EXEC, h)
    }
    /// Half `h`'s lane bit of the lane mask in `s[base:base+1]`. Exec's are kept in `%ex<h>`, made again after
    /// each instruction that names exec (`refresh_exec`).
    pub fn bit(&mut self, base: u8, h: usize) -> String {
        if base == zlocm_isa::gfx9::EXEC {
            return format!("%ex{h}");
        }
        let (t, p) = (self.t(), self.p());
        self.line(format!("and.b32 {t}, %s{}, %lmask; setp.ne.b32 {p}, {t}, 0", base as usize + h));
        p
    }
    /// Makes `%ex<h>` again from the exec mask.
    pub fn refresh_exec(&mut self) {
        for h in 0..self.halves {
            let t = self.t();
            let e = zlocm_isa::gfx9::EXEC as usize + h;
            self.line(format!("and.b32 {t}, %s{e}, %lmask; setp.ne.b32 %ex{h}, {t}, 0"));
        }
    }
    /// Writes a lane mask: lane bit = `preds[h]` for each half.
    pub fn put_mask(&mut self, dst: Operand, preds: &[String]) -> Result<()> {
        let Operand::S(n) = dst else { return unsupported(format!("lane mask written to {dst:?}")) };
        for (h, p) in preds.iter().enumerate() {
            self.line(format!("vote.sync.ballot.b32 %s{}, {p}, 0xffffffff", n as usize + h));
        }
        Ok(())
    }

    fn prologue(&mut self, k: &Kernel) -> Result<()> {
        let d = &k.descriptor;
        // Scalar registers start out equal in every thread: a branch on one the kernel never wrote stays uniform.
        for n in 0..128 {
            self.line(format!("mov.b32 %s{n}, 0"));
        }
        self.line("setp.ne.u32 %scc, 0, 0");
        // AMD work-item index of each half, the workgroup size from the dispatch packet, and the exec mask of
        // lanes inside the workgroup.
        self.line("mov.u32 %lane, %laneid; shl.b32 %lmask, 1, %lane; sub.u32 %lmasklt, %lmask, 1");
        self.line("mov.u32 %wave, %tid.x; shr.u32 %wave, %wave, 5");
        self.line("ld.param.u16 %bx, [packet+4]; ld.param.u16 %by, [packet+6]; ld.param.u16 %bz, [packet+8]");
        self.line("mul.lo.u32 %bsize, %bx, %by; mul.lo.u32 %bsize, %bsize, %bz");
        for h in 0..self.halves {
            let (i, q, x, y, z, p) = (self.t(), self.t(), self.t(), self.t(), self.t(), self.p());
            let v0 = self.v(0, h);
            self.line(format!("mad.lo.u32 {i}, %wave, {}, %lane; add.u32 {i}, {i}, {}", 32 * self.halves, 32 * h));
            self.line(format!("setp.lt.u32 {p}, {i}, %bsize"));
            self.line(format!("vote.sync.ballot.b32 %s{}, {p}, 0xffffffff", zlocm_isa::gfx9::EXEC as usize + h));
            // Packed work-item ids (GFX90A and later): x | y << 10 | z << 20.
            self.line(format!(
                "rem.u32 {x}, {i}, %bx; div.u32 {q}, {i}, %bx; rem.u32 {y}, {q}, %by; div.u32 {z}, {q}, %by"
            ));
            self.line(format!(
                "shl.b32 {y}, {y}, 10; shl.b32 {z}, {z}, 20; or.b32 {v0}, {x}, {y}; or.b32 {v0}, {v0}, {z}"
            ));
        }
        self.refresh_exec();
        let mut s = 0usize;
        for (u, n) in d.user_sgprs() {
            match u {
                UserSgpr::KernargSegmentPtr | UserSgpr::DispatchPtr => {
                    let (a, param) = (self.d(), if u == UserSgpr::DispatchPtr { "packet" } else { "kernarg" });
                    self.line(format!(
                        "mov.u64 {a}, {param}; cvta.param.u64 {a}, {a}; mov.b64 {{%s{s}, %s{}}}, {a}",
                        s + 1
                    ));
                }
                _ => (0..n as usize).for_each(|k| self.line(format!("mov.b32 %s{}, 0", s + k))),
            }
            s += n as usize;
        }
        // Kernel arguments preloaded into the SGPRs after these (KERNARG_PRELOAD_SPEC_LENGTH dwords) are loaded by
        // the 256 bytes of code at the entry, which hardware that preloads skips and this runs.
        let preloaded = (d.kernarg_preload & 0x7f) as usize;
        let count = if self.family == Family::Gfx12 { d.user_sgpr_count_gfx1250() } else { d.user_sgpr_count() };
        // gfx1250 assembly kernels may declare more user SGPRs than they enable (all 32): the rest hold nothing.
        let known = (s + preloaded) as u32;
        if known != count && !(self.family == Family::Gfx12 && known < count) {
            return unsupported(format!("{count} user SGPRs, of which zlocm knows {s}"));
        }
        s += preloaded;
        if self.family == Family::Gfx12 {
            (s..count as usize).for_each(|k| self.line(format!("mov.b32 %s{k}, 0")));
        }
        if self.family == Family::Gfx12 {
            // Architected workgroup ids: x in ttmp9, y | z << 16 in ttmp7; ttmp6 holds the cluster's shape and the
            // workgroup's place in it, zero for no clusters (as HW_REG_IB_STS2 reads); ttmp8[29:25] is the wave's
            // number in the workgroup.
            let t = self.t();
            self.line("mov.u32 %s117, %ctaid.x; mov.u32 %s114, 0; shl.b32 %s116, %wave, 25");
            self.line(format!("mov.u32 %s115, %ctaid.y; mov.u32 {t}, %ctaid.z; bfi.b32 %s115, {t}, %s115, 16, 16"));
        } else {
            self.workgroup_sgprs(d, s);
        }
        self.line("mov.u32 %ldsbase, lds; ld.param.u64 %codebase, [codebase]");
        self.line("mov.u32 %ldsend, %dynamic_smem_size; add.u32 %ldsend, %ldsend, %ldsbase");
        Ok(())
    }

    /// The system SGPRs from `s` on that a GFX9 kernel asks for: its workgroup ids, workgroup info and private
    /// segment offset.
    fn workgroup_sgprs(&mut self, d: &zlocm_loader::kernel::Descriptor, mut s: usize) {
        for (dim, on) in ["x", "y", "z"].iter().zip(d.workgroup_ids()) {
            if on {
                self.line(format!("mov.u32 %s{s}, %ctaid.{dim}"));
                s += 1;
            }
        }
        if d.workgroup_info() {
            self.line(format!("mov.b32 %s{s}, 0"));
            s += 1;
        }
        if d.private_segment() {
            self.line(format!("mov.b32 %s{s}, 0"));
        }
    }

    /// A called function's start: its state from the `zi` parameter, the code base and private segments from the
    /// others, the rest made as the kernel makes it.
    fn function_prologue(&mut self) {
        let _ = writeln!(self.body, "\t//@load");
        self.line("ld.param.u64 %codebase, [zc]");
        for h in 0..self.halves {
            self.line(format!("ld.param.u64 %priv{h}, [zp{h}]; cvta.to.local.u64 %priv{h}, %priv{h}"));
        }
        self.line("mov.u32 %lane, %laneid; shl.b32 %lmask, 1, %lane; sub.u32 %lmasklt, %lmask, 1");
        self.line("mov.u32 %wave, %tid.x; shr.u32 %wave, %wave, 5");
        self.line("mov.u32 %ldsbase, lds");
        self.line("mov.u32 %ldsend, %dynamic_smem_size; add.u32 %ldsend, %ldsend, %ldsbase");
        self.refresh_exec();
    }

    /// The function's PTX: `head`, then its registers (`vregs` the VGPRs it holds), its local memory (with
    /// `scratch`, the kernel's private segments of that many bytes) and its code.
    fn function(self, head: &str, vregs: &BTreeSet<u16>, scratch: Option<u32>) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "{head}\n{{");
        let _ = writeln!(o, "\t.reg .b32 %s<128>;\n\t.reg .pred %scc;");
        let _ =
            writeln!(o, "\t.reg .b32 %lane, %lmask, %lmasklt, %wave, %bx, %by, %bz, %bsize, %ldsbase, %ldsend, %sccw;");
        let _ = writeln!(o, "\t.reg .b64 %codebase, %zpg;\n\t.reg .pred %ex<2>;");
        // The exit a piece (`split_runs`) took, where one has exits.
        if self.body.contains("%zxc") {
            let _ = writeln!(o, "\t.reg .b32 %zxc;\n\t.reg .pred %pzx;");
        }
        for n in vregs.iter().chain(self.vregs.difference(vregs)) {
            let regs: Vec<String> = (0..self.halves).map(|h| format!("%v{n}_{h}")).collect();
            let _ = writeln!(o, "\t.reg .b32 {};", regs.join(", "));
        }
        let _ = writeln!(
            o,
            "\t.reg .b32 %t<{}>;\n\t.reg .b64 %d<{}>;\n\t.reg .pred %p<{}>;",
            self.t32.max(1),
            self.t64.max(1),
            self.tp.max(1)
        );
        if self.uses_trap_print {
            let _ = writeln!(o, "\t.local .align 4 .b8 trapbuf[{}];", 12 + 4 * TRAP_SGPRS);
        }
        if self.uses_tracebuf {
            let _ = writeln!(o, "\t.local .align 4 .b8 tracebuf[{}];", 4 * (3 + self.trace_values));
        }
        // Each lane half's private segment.
        // Each also as the generic address it came as, which calls pass on: a local address made generic again in
        // a function called from a function is not the caller's (ptxas; it took writes past the stack).
        let _ = writeln!(o, "\t.reg .b64 %priv<{}>;", self.halves);
        if let Some(scratch) = scratch {
            for h in 0..self.halves {
                let _ = writeln!(o, "\t.local .align 16 .b8 priv{h}_mem[{}];", scratch.max(16).next_multiple_of(16));
                let _ = writeln!(o, "\tmov.u64 %priv{h}, priv{h}_mem;");
            }
        }
        o.push_str(&self.body);
        o.push_str("}\n");
        o
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/lib.rs"]
mod tests;
