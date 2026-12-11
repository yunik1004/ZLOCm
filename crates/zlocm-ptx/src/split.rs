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

/// What a whole body names: each temporary's uses, and each label's branches (how many, and the line of the last).
struct Body<'a> {
    temps: HashMap<(u8, u32), usize>,
    refs: HashMap<&'a str, usize>,
    last: HashMap<&'a str, usize>,
}

impl<'a> Body<'a> {
    fn of(body: &'a str) -> Self {
        let mut named = Vec::new();
        let mut b = Body { temps: HashMap::new(), refs: HashMap::new(), last: HashMap::new() };
        for (k, l) in body.lines().enumerate() {
            temps(l, &mut named);
            for t in &named {
                *b.temps.entry(*t).or_default() += 1;
            }
            if let Some(t) = branch_target(l) {
                *b.refs.entry(t).or_default() += 1;
                b.last.insert(t, k);
            }
        }
        b
    }
}

/// A region being gathered, with what tells whether it is whole, kept as lines join it.
#[derive(Default)]
struct Region<'a> {
    lines: Vec<&'a str>,
    /// Uses of each temporary in it, and how many of those it does not hold all of.
    own: HashMap<(u8, u32), usize>,
    partial: usize,
    /// Branches in it by target, the labels it defines, and how many of those are branched to from outside it.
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
            if self.defined.contains(t) && *n == body.refs[t] {
                self.entered -= 1;
            }
        }
        if let Some(l) = label_of(line) {
            self.defined.insert(l);
            if self.inside.get(l).copied().unwrap_or(0) != body.refs.get(l).copied().unwrap_or(0) {
                self.entered += 1;
            }
        }
        for c in line.bytes() {
            self.depth += (c == b'{') as i64 - (c == b'}') as i64;
            self.unbalanced |= self.depth < 0;
        }
    }

    /// Whether it can be a piece: its braces balance, its temporaries and labels are its own.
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
/// A region is entered only at its start: every branch to a label it defines is in it (a label at its start stays in
/// the caller, before the call). Its branches out are its exits: the piece returns which it took, and the caller
/// branches there. A region holds nothing of the kernel's or function's start (before `BEGIN`), no return and no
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
    for (k, line) in body.lines().enumerate() {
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
                pieces.push_str(&cut(&run, &name, em, &mut out));
                run = Region::default();
            } else if run.lines.len() >= 8 * run_lines {
                run.flush(&mut out);
            }
            continue;
        }
        // A label branched to from before the run cannot be in it, nor one branched to from far after it (a long
        // loop's head: the run could not end before the loop does): the run ends there and the label stays out.
        let entered = label_of(line).is_some_and(|l| {
            seen.get(l).copied().unwrap_or(0) > run.inside.get(l).copied().unwrap_or(0)
                || whole_body.last.get(l).is_some_and(|&b| b > k + 4 * run_lines)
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

/// The piece `name` made of `run`, its call (with its exits) written to `out`.
fn cut(run: &Region, name: &str, em: &mut Em, out: &mut String) -> String {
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
    out.push_str(&call_sequence(name, &regs, em.halves, !exits.is_empty()));
    em.refresh_exec();
    out.push_str(&std::mem::take(&mut em.body));
    for (k, e) in exits.iter().enumerate() {
        let _ = writeln!(out, "\tsetp.eq.u32 %pzx, %zxc, {};\n\t@%pzx bra.uni {e};", k + 1);
    }
    piece(name, &regs, &code, exits.len(), em)
}

/// The function `name` running `text` on the state `regs` (which holds EXEC), from and back to its parameters, with
/// the code base, private segments, lane values and exec predicates made as a called function makes them, and the
/// temporaries the caller has (`em`'s counts). With `exits`, `text` leaves by branching to ZX1 .. ZX<exits>, and
/// the word after the state says which it took (0: none, it ran to its end).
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
    let mut values = Em::new(em.halves);
    values.called_values();
    o.push_str(&values.body);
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

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/split.rs"]
mod tests;
