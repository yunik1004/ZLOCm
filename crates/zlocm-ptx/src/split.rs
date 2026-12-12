//! Cutting a long kernel or function into pieces: ptxas's time and memory grow faster than the size of a function
//! (one of 590,000 lines took it over 50 GB, even at -O0), so regions of a few thousand lines become functions of
//! their own, called with the state they name.

use super::{Em, Reg, call_sequence, move_state, registers, state_bytes};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

/// Where the translation may cut: between instructions.
pub(crate) const CUT: &str = "\t//@cut";
/// Where a kernel's or function's own start ends: nothing before it goes into a piece.
pub(crate) const BEGIN: &str = "\t//@begin";
/// Between a function's pieces and its definition, so that `Module::parts` can make the function alone visible.
pub(crate) const MARK: &str = "//@pieces\n";

/// Lines of a region past which it becomes a piece: 16,000, or `ZLOCM_RUN_LINES` (tests cut small kernels with it).
pub(crate) fn run_lines() -> usize {
    std::env::var("ZLOCM_RUN_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(16_000).max(1)
}

/// Words of a line that only the kernel or the function itself can run: the dispatch packet, kernel parameters,
/// trap and trace buffers, its own parameters.
const FOREIGN: &[&str] = &["kernarg", "packet", "trapbuf", "tracebuf", "%bx", "%by", "%bz", "%bsize", "[zi", "[zo"];

/// The label a branch line jumps to.
pub(crate) fn branch_target(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    words.find(|w| *w == "bra" || w.starts_with("bra."))?;
    words.next()?.strip_suffix(';')
}

/// The label a line defines.
pub(crate) fn label_of(line: &str) -> Option<&str> {
    line.strip_suffix(':').filter(|l| !l.starts_with('\t') && !l.contains(' '))
}

/// The temporaries (`%t`, `%d`, `%p` and a number) `line` names, into `out`.
fn temps(line: &str, out: &mut Vec<(u8, u32)>) {
    out.clear();
    let b = line.as_bytes();
    let mut i = 0;
    while let Some(k) = line[i..].find('%') {
        let at = i + k + 1;
        i = at;
        if let Some(&c @ (b't' | b'd' | b'p')) = b.get(at) {
            let end = (at + 1..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
            if end > at + 1 && !b.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                out.push((c, line[at + 1..end].parse().unwrap_or(0)));
            }
        }
    }
}

/// What a whole body names: each temporary's uses, and each label's branches.
struct Body<'a> {
    temps: HashMap<(u8, u32), usize>,
    refs: HashMap<&'a str, usize>,
}

impl<'a> Body<'a> {
    fn of(body: &'a str) -> Self {
        let mut named = Vec::new();
        let mut b = Body { temps: HashMap::new(), refs: HashMap::new() };
        for l in body.lines() {
            temps(l, &mut named);
            for t in &named {
                *b.temps.entry(*t).or_default() += 1;
            }
            if let Some(t) = branch_target(l) {
                *b.refs.entry(t).or_default() += 1;
            }
        }
        b
    }
}

/// Whether a piece may be entered at label `l` from outside: an instruction's address (`L<offset>`) or a jump over
/// placed blocks (`ZP<n>`), between instructions, where the state is all in registers.
fn entry_label(l: &str) -> bool {
    ["L", "ZP"]
        .iter()
        .any(|p| l.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// A region being gathered, with what tells whether it is whole, kept as lines join it.
#[derive(Default)]
struct Region<'a> {
    lines: Vec<&'a str>,
    /// Uses of each temporary in it, and how many of those it does not hold all of.
    own: HashMap<(u8, u32), usize>,
    partial: usize,
    /// Branches in it by target, the labels it defines, and how many of those are branched to from outside it and
    /// cannot be entries (`entry_label`).
    inside: HashMap<&'a str, usize>,
    defined: HashSet<&'a str>,
    entered: usize,
    depth: i64,
    unbalanced: bool,
}

impl<'a> Region<'a> {
    fn push(&mut self, line: &'a str, body: &Body<'a>, named: &mut Vec<(u8, u32)>) {
        self.lines.push(line);
        temps(line, named);
        for t in named.iter() {
            let n = self.own.entry(*t).or_default();
            if *n == 0 {
                self.partial += 1;
            }
            *n += 1;
            if *n == body.temps[t] {
                self.partial -= 1;
            }
        }
        if let Some(t) = branch_target(line) {
            let n = self.inside.entry(t).or_default();
            *n += 1;
            if self.defined.contains(t) && *n == body.refs[t] && !entry_label(t) {
                self.entered -= 1;
            }
        }
        if let Some(l) = label_of(line) {
            self.defined.insert(l);
            if self.inside.get(l).copied().unwrap_or(0) != body.refs.get(l).copied().unwrap_or(0) && !entry_label(l) {
                self.entered += 1;
            }
        }
        for c in line.bytes() {
            self.depth += (c == b'{') as i64 - (c == b'}') as i64;
            self.unbalanced |= self.depth < 0;
        }
    }

    /// Whether it can be a piece: its braces balance, its temporaries are its own, and so are its labels but entries.
    fn is_whole(&self) -> bool {
        !self.unbalanced && self.depth == 0 && self.entered == 0 && self.partial == 0
    }

    /// Its lines, then into `out`.
    fn flush(&mut self, out: &mut String) {
        for l in self.lines.drain(..) {
            out.push_str(l);
            out.push('\n');
        }
        *self = Region::default();
    }
}

/// `body` (a function's or kernel's, after its calls are made) with regions of `run_lines` lines or more cut, at
/// instruction boundaries (`CUT`), into pieces, functions called with the state they name; and the pieces' PTX.
/// Out-of-line blocks are first moved next to their branch (`place`). A region is entered at its start, and at the
/// labels between instructions (`entry_label`) branched to from outside it, its entries (a label at its start stays
/// in the caller, before the call); any other label it defines is branched to only from inside it. Its branches out
/// are its exits: the piece returns which it took, and the caller branches there. A region holds nothing of the kernel's or function's start (before `BEGIN`), no return and no
/// `FOREIGN` word, and its braces balance and its temporaries are named nowhere else. Each piece starts as a called
/// function does and ends writing its state back; the caller then derives its exec predicates again (EXEC may have
/// changed in the piece).
pub(crate) fn split(body: &str, entry: u32, em: &mut Em, run_lines: usize) -> (String, String) {
    if body.lines().count() < run_lines {
        let mut out = String::with_capacity(body.len());
        for l in body.lines().filter(|l| *l != CUT && *l != BEGIN) {
            out.push_str(l);
            out.push('\n');
        }
        return (out, String::new());
    }
    let placed = place(body, run_lines);
    let body = placed.as_str();
    let whole_body = Body::of(body);
    let mut named = Vec::new();
    let mut run = Region::default();
    // Branches to each label before the line at hand.
    let mut seen = HashMap::<&str, usize>::new();
    // Whether the kernel's or function's start is behind.
    let mut begun = !body.contains(BEGIN);
    // The caller's body is `out` from here (`em.body` takes what `refresh_exec` writes).
    em.body.clear();
    let mut out = String::with_capacity(body.len());
    let mut pieces = String::new();
    for line in body.lines() {
        if line == BEGIN {
            begun = true;
            continue;
        }
        if line == CUT {
            if run.lines.len() < run_lines {
                continue;
            }
            if run.is_whole() {
                let name = format!("zlocm_c{entry}_{}", pieces.matches(".func").count());
                pieces.push_str(&cut(&run, &whole_body, &name, em, &mut out));
                run = Region::default();
            } else if run.lines.len() >= 8 * run_lines {
                run.flush(&mut out);
            }
            continue;
        }
        // A label that cannot be an entry, branched to from before the run, cannot be in it: the run ends there.
        let entered = label_of(line).is_some_and(|l| {
            !entry_label(l) && seen.get(l).copied().unwrap_or(0) > run.inside.get(l).copied().unwrap_or(0)
        });
        let barrier = !begun
            || line.contains("ret;")
            || line.contains("exit;")
            || line.contains("//@")
            || FOREIGN.iter().any(|w| line.contains(w))
            || entered
            || (run.lines.is_empty() && label_of(line).is_some());
        if let Some(t) = branch_target(line) {
            *seen.entry(t).or_default() += 1;
        }
        if barrier {
            run.flush(&mut out);
            out.push_str(line);
            out.push('\n');
        } else {
            run.push(line, &whole_body, &mut named);
        }
    }
    run.flush(&mut out);
    (out, pieces)
}

/// Whether `line` never falls through to the next: an unconditional branch, a return, a trap or an exit.
fn transfers(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("bra ") || t.starts_with("bra.uni ") || matches!(t, "ret;" | "trap;" | "exit;")
}

/// `body` with its out-of-line blocks moved next to the code that branches to them. Compilers put a region's rare
/// paths far after it, and those branch back into its middle, which keeps any region holding both from being a
/// piece (each is entered from afar). Such a block, a chain of lines from a label after a line that never falls
/// through to the first line that never does, is reached only by branches and leaves only by them, so it may stand
/// anywhere no line falls into: when every branch to it is before it, more than `most` lines, it moves to just after
/// the last, jumped over (`bra.uni ZP<n>`), or, when that branch is in a block that moves, just after that block.
/// Blocks of `most` lines or more stay (code, not a rare path). Nothing before `BEGIN` moves, and marks (`CUT`,
/// `BEGIN`) do not count as lines.
pub(crate) fn place(body: &str, most: usize) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let mark = |l: &str| l == CUT || l == BEGIN;
    let begin = lines.iter().position(|l| *l == BEGIN).map_or(0, |b| b + 1);
    // The chains, (first line, last line), in order.
    let mut chains: Vec<(usize, usize)> = Vec::new();
    let mut last = None;
    let mut k = begin;
    while k < lines.len() {
        let l = lines[k];
        if mark(l) {
            k += 1;
            continue;
        }
        if label_of(l).is_some() && last.is_some_and(|p: usize| transfers(lines[p])) {
            if let Some(end) = (k..lines.len()).find(|&j| !mark(lines[j]) && transfers(lines[j])) {
                chains.push((k, end));
                last = Some(end);
                k = end + 1;
                continue;
            }
        }
        last = Some(k);
        k += 1;
    }
    if chains.is_empty() {
        return body.to_string();
    }
    let chain_at = |line: usize| -> Option<usize> {
        let c = chains.partition_point(|&(start, _)| start <= line).checked_sub(1)?;
        (line <= chains[c].1).then_some(c)
    };
    let mut label_chain = HashMap::new();
    for (c, &(start, end)) in chains.iter().enumerate() {
        for l in &lines[start..=end] {
            if let Some(label) = label_of(l) {
                label_chain.insert(label, c);
            }
        }
    }
    // The last line branching into each chain from outside it, and whether any does from after it.
    let mut last_branch = vec![None::<usize>; chains.len()];
    let mut from_after = vec![false; chains.len()];
    for (k, l) in lines.iter().enumerate() {
        let Some(&c) = branch_target(l).and_then(|t| label_chain.get(t)) else { continue };
        let (start, end) = chains[c];
        if k > end {
            from_after[c] = true;
        } else if k < start {
            last_branch[c] = Some(last_branch[c].map_or(k, |b: usize| b.max(k)));
        }
    }
    // Where each chain moves: after line `after`, in `groups[after]` (in order), or after the chain it follows.
    let mut moved = vec![false; chains.len()];
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut anchor_of = vec![usize::MAX; chains.len()];
    for c in 0..chains.len() {
        let (start, end) = chains[c];
        // Near enough already (a region may hold both), or too long to be a rare path.
        let Some(b) =
            last_branch[c].filter(|&b| !from_after[c] && b >= begin && start > b + most && end - start < most)
        else {
            continue;
        };
        let a = chain_at(b);
        // From a chain that moves: right after it.
        if let Some(a) = a.filter(|&a| moved[a]) {
            let group = groups.get_mut(&anchor_of[a]).unwrap();
            let at = group.iter().position(|&x| x == a).unwrap() + 1;
            group.insert(at, c);
            anchor_of[c] = anchor_of[a];
            moved[c] = true;
        } else {
            groups.entry(b).or_default().push(c);
            anchor_of[c] = b;
            moved[c] = true;
        }
    }
    let mut out = String::with_capacity(body.len() + 1);
    let mut k = 0;
    let mut jumps = 0;
    while k < lines.len() {
        if let Some(c) = chain_at(k).filter(|&c| moved[c] && chains[c].0 == k) {
            k = chains[c].1 + 1;
            continue;
        }
        out.push_str(lines[k]);
        out.push('\n');
        if let Some(group) = groups.get(&k) {
            // Jumped over: the code after line k runs on.
            let _ = writeln!(out, "\tbra.uni ZP{jumps};");
            for &c in group {
                for l in &lines[chains[c].0..=chains[c].1] {
                    out.push_str(l);
                    out.push('\n');
                }
            }
            let _ = writeln!(out, "ZP{jumps}:");
            jumps += 1;
        }
        k += 1;
    }
    out
}

/// The piece `name` made of `run`, its call (with its exits and entries) written to `out`. Entry k (from 1; 0 is
/// the run's start) is the k-th label in it branched to from outside it: there the caller sets `%zxc` to k and
/// branches back to the call, which passes it.
fn cut(run: &Region, body: &Body, name: &str, em: &mut Em, out: &mut String) -> String {
    let entries: Vec<&str> = run
        .lines
        .iter()
        .filter_map(|l| label_of(l))
        .filter(|l| run.inside.get(l).copied().unwrap_or(0) != body.refs.get(l).copied().unwrap_or(0))
        .collect();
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
    // The state it names, and EXEC, from which it derives its exec predicates.
    let mut regs = registers(&text);
    regs.extend((0..em.halves).map(|h| Reg::S(zlocm_isa::gfx9::EXEC + h as u8)));
    let regs: Vec<Reg> = regs.into_iter().collect();
    if !entries.is_empty() {
        let _ = writeln!(out, "\tmov.b32 %zxc, 0;\nZE_{name}:");
    }
    out.push_str(&call_sequence(name, &regs, em.halves, !exits.is_empty(), !entries.is_empty()));
    em.refresh_exec();
    out.push_str(&std::mem::take(&mut em.body));
    for (k, e) in exits.iter().enumerate() {
        let _ = writeln!(out, "\tsetp.eq.u32 %pzx, %zxc, {};\n\t@%pzx bra.uni {e};", k + 1);
    }
    if !entries.is_empty() {
        let _ = writeln!(out, "\tbra.uni ZA_{name};");
        for (k, e) in entries.iter().enumerate() {
            let _ = writeln!(out, "{e}:\n\tmov.b32 %zxc, {};\n\tbra.uni ZE_{name};", k + 1);
        }
        let _ = writeln!(out, "ZA_{name}:");
    }
    piece(name, &regs, &code, exits.len(), &entries, em)
}

/// The function `name` running `text` on the state `regs` (which holds EXEC), from and back to its parameters, with
/// the code base, private segments, lane values and exec predicates made as a called function makes them, and the
/// temporaries the caller has (`em`'s counts). With `exits`, `text` leaves by branching to ZX1 .. ZX<exits>, and
/// the word after the state says which it took (0: none, it ran to its end). With `entries`, the word after the
/// state in says where it starts: at its start (0) or at entry k's label.
fn piece(name: &str, regs: &[Reg], text: &str, exits: usize, entries: &[&str], em: &Em) -> String {
    let bytes = state_bytes(regs.len());
    let out = if exits > 0 { bytes + 16 } else { bytes };
    let input = if entries.is_empty() { bytes } else { bytes + 16 };
    let mut o = format!(
        ".func (.param .align 16 .b8 zo[{out}]) {name}(.param .align 16 .b8 zi[{input}], .param .b64 zc, .param .b64 zp0, .param .b64 zp1)\n{{\n"
    );
    o.push_str("\t.reg .b32 %s<128>;\n\t.reg .pred %scc, %pze;\n");
    o.push_str("\t.reg .b32 %lane, %lmask, %lmasklt, %wave, %ldsbase, %ldsend, %sccw, %zx;\n");
    o.push_str("\t.reg .b64 %codebase, %zpg, %ldsg;\n\t.reg .pred %ex<2>;\n");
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
    let mut values = Em::new(em.halves);
    values.global_lds = em.global_lds;
    values.called_values();
    o.push_str(&values.body);
    for h in 0..em.halves {
        let e = zlocm_isa::gfx9::EXEC as usize + h;
        let _ = writeln!(o, "\tand.b32 %zx, %s{e}, %lmask;\n\tsetp.ne.b32 %ex{h}, %zx, 0;");
    }
    if !entries.is_empty() {
        let _ = writeln!(o, "\tld.param.b32 %zx, [zi+{bytes}];");
        for (k, e) in entries.iter().enumerate() {
            let _ = writeln!(o, "\tsetp.eq.u32 %pze, %zx, {};\n\t@%pze bra.uni {e};", k + 1);
        }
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

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/split.rs"]
mod tests;
