//! Unit tests of `zlocm-ptx/src/split.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::{ENTRY, TranslateMode, translate_cut};
use std::collections::BTreeMap;

const KERNELS: &[(&str, &[u8])] = &[
    ("gfx950", include_bytes!("../../data/gfx950/basic.co")),
    ("gfx950", include_bytes!("../../data/gfx950/features.co")),
    ("gfx950", include_bytes!("../../data/gfx950/cooperative.co")),
    ("gfx950", include_bytes!("../../data/gfx950/matrix.co")),
    ("gfx1250", include_bytes!("../../data/gfx1250/cooperative.co")),
    ("gfx1250", include_bytes!("../../data/gfx1250/basic.co")),
    ("gfx1250", include_bytes!("../../data/gfx1250/features.co")),
];

/// The functions of a module by name (the kernel's is `ENTRY`), each the lines of its code: its head, register
/// declarations and braces left out.
fn functions(ptx: &str) -> BTreeMap<String, Vec<&str>> {
    let mut out = BTreeMap::new();
    let mut lines = ptx.lines().peekable();
    while let Some(l) = lines.next() {
        let head = l.strip_prefix(".visible ").unwrap_or(l);
        if !(head.starts_with(".func ") || head.starts_with(".entry ")) || l.ends_with(';') {
            continue;
        }
        // The word before the first `(` that follows one.
        let name = head.split('(').find_map(|w| w.rsplit([' ', ')']).next().filter(|w| !w.is_empty())).unwrap();
        let mut code = Vec::new();
        for l in lines.by_ref() {
            if l == "}" {
                break;
            }
            if !(l.is_empty() || l == "{" || l.starts_with('.') || l.trim_start().starts_with(".reg")) {
                code.push(l);
            }
        }
        out.insert(name.to_string(), code);
    }
    out
}

/// What a piece runs, between the state it loads (and the values it makes) and the state it stores.
fn core<'a>(piece: &[&'a str]) -> Vec<&'a str> {
    let exec = |l: &str| l.starts_with("\tand.b32 %zx, %s12") || l.starts_with("\tsetp.ne.b32 %ex");
    let start = piece.iter().position(|l| l.starts_with("\tadd.u32 %ldsend")).unwrap() + 1;
    let start = start + piece[start..].iter().take_while(|l| exec(l)).count();
    // The branch to the entry the caller passed.
    let entry = |l: &str| {
        l.starts_with("\tld.param.b32 %zx, [zi+") || l.starts_with("\tsetp.eq.u32 %pze") || l.starts_with("\t@%pze bra")
    };
    let start = start + piece[start..].iter().take_while(|l| entry(l)).count();
    let end = piece.iter().rposition(|l| *l == "\tret;").unwrap();
    let end = end
        - piece[..end]
            .iter()
            .rev()
            .take_while(|l| l.starts_with("\tst.param") || l.starts_with("\tselp.b32 %sccw"))
            .count();
    let code = &piece[start..end];
    code[..code.iter().position(|l| *l == "\tmov.b32 %zx, 0;").unwrap_or(code.len())].to_vec()
}

/// `ptx` with each call of a piece replaced by what the piece runs: the code as it was before it was cut.
fn inline_pieces(ptx: &str) -> BTreeMap<String, Vec<String>> {
    let all = functions(ptx);
    let cores: BTreeMap<&str, Vec<&str>> =
        all.iter().filter(|(n, _)| n.starts_with("zlocm_c")).map(|(n, b)| (n.as_str(), core(b))).collect();
    let mut out = BTreeMap::new();
    for (name, code) in all.iter().filter(|(n, _)| !n.starts_with("zlocm_c")) {
        let mut lines = Vec::new();
        let mut k = 0;
        while k < code.len() {
            // A call with entries: the start's entry number and the label the entries branch back to.
            if code[k] == "\tmov.b32 %zxc, 0;" && code.get(k + 1).is_some_and(|l| l.starts_with("ZE_")) {
                k += 2;
                continue;
            }
            let call = (code[k] == "\t{" && code.get(k + 1).is_some_and(|l| l.contains(".param .align 16 .b8 ci[")))
                .then(|| k + code[k..].iter().position(|l| *l == "\t}").unwrap())
                .and_then(|end| {
                    let callee = code[k..end].iter().find_map(|l| l.split("call.uni (co), ").nth(1))?;
                    Some((end, cores.get(callee.split(',').next()?)?))
                });
            let Some((end, piece)) = call else {
                lines.push(code[k].to_string());
                k += 1;
                continue;
            };
            k = end + 1;
            // The caller's exec predicates made again.
            let exec = |l: &str| {
                l.starts_with("\tand.b32 %t") && (l.ends_with(", %s126, %lmask;") || l.ends_with(", %s127, %lmask;"))
                    || l.starts_with("\tsetp.ne.b32 %ex")
            };
            while code.get(k).is_some_and(|l| exec(l)) {
                k += 1;
            }
            let mut exits = Vec::new();
            while code.get(k).is_some_and(|l| l.starts_with("\tsetp.eq.u32 %pzx, %zxc")) {
                exits.push(code[k + 1].rsplit(' ').next().unwrap().trim_end_matches(';'));
                k += 2;
            }
            // Each entry's label, setting its number and branching back to the call: the piece has the label.
            if code.get(k).is_some_and(|l| l.starts_with("\tbra.uni ZA_")) {
                k += code[k..].iter().position(|l| l.starts_with("ZA_")).unwrap() + 1;
            }
            for l in piece {
                let mut l = l.to_string();
                for (n, e) in exits.iter().enumerate().rev() {
                    l = l.replace(&format!("ZX{}", n + 1), e);
                }
                lines.push(l);
            }
        }
        out.insert(name.clone(), lines);
    }
    out
}

/// Cut into pieces as small as they can be, every test kernel runs what it runs whole: each piece, put back where it
/// is called, gives the code back as it was.
#[test]
fn pieces_put_back_give_the_code() {
    let (mut cut, mut entered) = (0, 0);
    for (arch, co) in KERNELS {
        let profile = zlocm_isa::profile(arch).unwrap();
        let image = zlocm_loader::kernel::image(co).unwrap();
        for k in zlocm_loader::kernel::kernels(co).unwrap() {
            let whole =
                translate_cut(&k, &image, profile, 86, Some(usize::MAX), false, TranslateMode::Plain).unwrap().ptx;
            for lines in [7, 40] {
                let ptx = translate_cut(&k, &image, profile, 86, Some(lines), false, TranslateMode::Plain).unwrap().ptx;
                cut += ptx.matches(".func (.param .align 16 .b8 zo[").count();
                entered += ptx.matches("\nZE_").count();
                // The whole code with its out-of-line blocks placed as cutting places them.
                let whole: BTreeMap<String, Vec<String>> = functions(&whole)
                    .into_iter()
                    .map(|(n, c)| (n, place(&c.join("\n"), lines).lines().map(str::to_string).collect()))
                    .collect();
                let back = inline_pieces(&ptx);
                for (name, code) in &whole {
                    let got = &back[name];
                    let at = code.iter().zip(got).position(|(a, b)| a != b).unwrap_or(code.len().min(got.len()));
                    assert_eq!(
                        got.get(at.saturating_sub(2)..(at + 3).min(got.len())),
                        code.get(at.saturating_sub(2)..(at + 3).min(code.len())),
                        "{arch} {} {name} cut at {lines}: line {at}",
                        k.name
                    );
                }
                assert_eq!(back.len(), whole.len());
            }
        }
    }
    assert!(cut > 100 && entered > 10, "{cut} pieces, {entered} with entries");
}

/// A body shorter than a piece is left whole, without its marks.
#[test]
fn short_bodies_stay_whole() {
    let mut em = Em::new(2);
    let body = format!("\tmov.b32 %s0, 1;\n{BEGIN}\n\tmov.b32 %s1, %s0;\n{CUT}\n");
    let (out, pieces) = split(&body, 0, &mut em, 100);
    assert_eq!(out, "\tmov.b32 %s0, 1;\n\tmov.b32 %s1, %s0;\n");
    assert!(pieces.is_empty());
}

/// A straight run becomes pieces of the run's length, called with the state they name and EXEC; the start of the
/// kernel stays in it.
#[test]
fn straight_runs_become_pieces() {
    let mut em = Em::new(1);
    let mut body = format!("\tld.param.u64 %codebase, [codebase];\n\tmov.u32 %lane, %laneid;\n{BEGIN}\n");
    for n in 0..12 {
        body += &format!("\tadd.u32 %s{n}, %s{n}, 1;\n{CUT}\n");
    }
    let (out, pieces) = split(&body, 5, &mut em, 4);
    assert_eq!(pieces.matches(".func ").count(), 3, "{pieces}");
    assert!(pieces.contains("zlocm_c5_0(") && pieces.contains("zlocm_c5_2("));
    assert!(out.starts_with("\tld.param.u64 %codebase, [codebase];\n\tmov.u32 %lane, %laneid;\n"), "{out}");
    assert_eq!(out.matches("call.uni (co), zlocm_c5_").count(), 3);
    // The first piece passes s0..s3 and EXEC (s126).
    let first = &pieces[..pieces.find("ret;").unwrap()];
    assert!(first.contains("zi[32]") && first.contains("%s126"), "{first}");
    assert!(!first.contains("%s4,") && !first.contains("%codebase, [codebase]"));
}

/// A branch out of a region is an exit: the piece returns which it took and the caller branches there.
#[test]
fn branches_out_are_exits() {
    let mut em = Em::new(1);
    let mut body = format!("{BEGIN}\n");
    for n in 0..4 {
        body += &format!("\tadd.u32 %s{n}, %s{n}, 1;\n\t@%scc bra.uni L9;\n{CUT}\n");
    }
    body += "L9:\n\tmov.b32 %s0, 0;\n";
    let (out, pieces) = split(&body, 0, &mut em, 8);
    assert!(pieces.contains("@%scc bra.uni ZX1;") && pieces.contains("ZX1:\n\tmov.b32 %zx, 1;"), "{pieces}");
    assert!(out.contains("ld.param.b32 %zxc, [co+") && out.contains("setp.eq.u32 %pzx, %zxc, 1;\n\t@%pzx bra.uni L9;"));
    assert!(out.ends_with("L9:\n\tmov.b32 %s0, 0;\n"), "{out}");
}

/// A label between instructions branched to from outside the run is an entry of its piece: the caller's label sets
/// its number and branches back to the call, and the piece starts there. Another label so branched to stays out of
/// pieces, and a temporary the kernel's start names too keeps every region it is in whole.
#[test]
fn entered_regions_and_shared_temporaries_stay() {
    let body = |label: &str| {
        // The branch in the start, which stays in the caller.
        let mut body = format!("\t@%scc bra.uni {label};\n{BEGIN}\n");
        for n in 0..3 {
            body += &format!("\tadd.u32 %s{n}, %s{n}, 1;\n{CUT}\n");
        }
        body += &format!("{label}:\n\tadd.u32 %s7, %s7, 1;\n{CUT}\n");
        for n in 3..6 {
            body += &format!("\tadd.u32 %s{n}, %s{n}, 1;\n{CUT}\n");
        }
        body
    };
    let (out, pieces) = split(&body("L1"), 0, &mut Em::new(1), 8);
    assert!(
        pieces.contains("\tsetp.eq.u32 %pze, %zx, 1;\n\t@%pze bra.uni L1;\n") && pieces.contains("\nL1:\n"),
        "{pieces}"
    );
    assert!(pieces.contains("zi[48]") && out.contains("\tst.param.b32 [ci+32], %zxc;"), "{pieces}{out}");
    let call = "\tmov.b32 %zxc, 0;\nZE_zlocm_c0_0:\n";
    let stub = "\tbra.uni ZA_zlocm_c0_0;\nL1:\n\tmov.b32 %zxc, 1;\n\tbra.uni ZE_zlocm_c0_0;\nZA_zlocm_c0_0:\n";
    assert!(out.contains(call) && out.contains(stub), "{out}");
    let (_, pieces) = split(&body("T1"), 0, &mut Em::new(1), 3);
    assert!(pieces.matches(".func ").count() >= 1);
    assert!(!pieces.contains("T1:"), "{pieces}");
    let mut em = Em::new(1);
    let mut body = format!("\tmov.b32 %t0, 0;\n{BEGIN}\n");
    for n in 0..6 {
        body += &format!("\tadd.u32 %t0, %s{n}, 1;\n{CUT}\n");
    }
    let (out, pieces) = split(&body, 0, &mut em, 2);
    assert!(pieces.is_empty() && out.matches("%t0").count() == 7, "{pieces}");
}

/// What only the kernel has (its parameters, the dispatch packet) is never in a piece.
#[test]
fn kernel_parameters_stay() {
    let mut em = Em::new(1);
    let mut body = format!("{BEGIN}\n");
    for n in 0..8 {
        body += &format!("\tld.param.u32 %s{n}, [kernarg+{}];\n{CUT}\n", 4 * n);
    }
    let (out, pieces) = split(&body, 0, &mut em, 2);
    assert!(pieces.is_empty() && out.matches("kernarg").count() == 8);
    assert!(!out.contains(ENTRY));
}

/// A block far after the code branching to it, which branches back into that code, moves next to the branch,
/// jumped over; one branched to from after it, or one already near, stays.
#[test]
fn out_of_line_blocks_move_to_their_branch() {
    let mut body = format!("{BEGIN}\n\t@%scc bra.uni L100;\nL50:\n");
    for n in 0..6 {
        body += &format!("\tadd.u32 %s{n}, %s{n}, 1;\n{CUT}\n");
    }
    body += "\tbra.uni L200;\nL100:\n\tmov.b32 %s9, 0;\n\tbra.uni L50;\nL200:\n\tret;\nL300:\n\tbra.uni L50;\n";
    body += "\tbra.uni L300;\n";
    let placed = place(&body, 4);
    let want = format!(
        "{BEGIN}\n\t@%scc bra.uni L100;\n\tbra.uni ZP0;\nL100:\n\tmov.b32 %s9, 0;\n\tbra.uni L50;\nZP0:\nL50:\n"
    );
    assert!(placed.starts_with(&want), "{placed}");
    // L300 is branched to from after it: it stays, as does the rest.
    assert!(placed.ends_with("\tbra.uni L200;\nL200:\n\tret;\nL300:\n\tbra.uni L50;\n\tbra.uni L300;\n"), "{placed}");
    assert_eq!(placed.lines().count(), body.lines().count() + 2);
    // Not moved when the branch is near enough already.
    assert_eq!(place(&body, 100), body);
}

/// After a piece the caller derives its exec predicates from EXEC alone, whatever VSKIP is at the end of the code:
/// no cut is made where VSKIP may be set (`Em::cut_point`).
#[test]
fn exec_after_a_piece_ignores_a_later_vskip() {
    let mut em = Em::new(1);
    em.vskip = Some("%p9".into());
    let mut body = format!("{BEGIN}\n");
    for n in 0..8 {
        body += &format!("\tadd.u32 %s{n}, %s{n}, 1;\n{CUT}\n");
    }
    let (out, pieces) = split(&body, 0, &mut em, 4);
    assert!(!pieces.is_empty(), "{out}");
    assert!(out.contains("setp.ne.b32 %ex0") && !out.contains("%p9"), "{out}");
}
