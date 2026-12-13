//! `cargo xtask gen-isa [IMAGE]`: the opcode tables of gfx950 and gfx1250, read from ROCm's own disassembler.
//!
//! For every opcode of every encoding format it builds one instruction word with fixed, valid operand fields,
//! disassembles all of them with the image's llvm-mc (the only part run in the container) and writes
//! crates/zlocm-isa/src/tables/<arch>.rs, a Rust table per format: the mnemonic of each opcode, "" where llvm-mc
//! rejects it. GFX9 targets (gfx950) and GFX12 targets (gfx1250) have formats of their own; a dual-issue format
//! (VOPD, VOPD3) has a table for each of its two operations (X, Y), the other one a v_dual_mov_b32. It writes too
//! tests/data/<arch>/opcodes.txt, one instruction of each opcode (its format, opcode, bytes in hex and llvm-mc's
//! text), and tests/data/<arch>/forms.txt, every form of an instruction those encodings reach (`variant_forms`); the
//! translation tests translate both lists. A file is replaced only once its generation succeeded.

use crate::util::{OrdMap, die, image, owner, re, read, root, run as run_cmd};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

type Words = Box<dyn Fn(u32) -> Vec<u32>>;

/// An encoding format: its name, opcode count, and instruction words of an opcode to try in order. Operand fields
/// s0/s4/s6, v0/v2/v4 are valid for any width; an opcode whose first variant is rejected (an unused field set, say)
/// is tried with the next.
struct Format {
    name: &'static str,
    n: u32,
    variants: Vec<Words>,
}

fn f(name: &'static str, n: u32, variants: Vec<Words>) -> Format {
    Format { name, n, variants }
}

fn w(g: impl Fn(u32) -> Vec<u32> + 'static) -> Words {
    Box::new(g)
}

fn sop() -> Vec<Format> {
    vec![
        f("SOP2", 128, vec![w(|op| vec![0x80000000 | op << 23 | 6 << 8 | 4])]),
        f("SOPK", 32, vec![w(|op| vec![0xB0000000 | op << 23 | 0x10])]),
        f("SOP1", 256, vec![w(|op| vec![0xBE800000 | op << 8 | 4]), w(|op| vec![0xBE800000 | op << 8])]),
        f("SOPC", 128, vec![w(|op| vec![0xBF000000 | op << 16 | 6 << 8 | 4])]),
        f("SOPP", 128, vec![w(|op| vec![0xBF800000 | op << 16])]),
    ]
}

fn vop2() -> Words {
    w(|op| vec![op << 25 | 1 << 17 | 2 << 9 | 0x100])
}

fn vop1() -> Vec<Words> {
    // The second: v_nop takes no operands, every field zero.
    vec![w(|op| vec![0x7E000000 | 1 << 17 | op << 9 | 0x100]), w(|op| vec![0x7E000000 | op << 9])]
}

fn vopc() -> Words {
    w(|op| vec![0x7C000000 | op << 17 | 2 << 9 | 0x100])
}

/// DS address, data0, data1, vdst fields of the second word.
const DS_OPERANDS: [u32; 6] = [4 << 24, 2 << 8, 2 << 8 | 3 << 16, 4 << 24 | 2 << 8, 4 << 24 | 2 << 8 | 3 << 16, 0];

fn gfx9() -> Vec<Format> {
    // The last: loads to LDS, which have neither destination nor data.
    let flat = |seg: u32, saddr: u32| -> Vec<Words> {
        [4 << 24, 2 << 8, 4 << 24 | 2 << 8, 0]
            .into_iter()
            .map(|v| w(move |op| vec![0xDC000000 | seg << 14 | op << 18, saddr << 16 | v]))
            .collect()
    };
    let mut out = sop();
    out.extend([
        // The second: s_memtime and the cache controls take no base, s_dcache_inv no destination either.
        f(
            "SMEM",
            256,
            vec![w(|op| vec![0xC0000000 | op << 18 | 1 << 17 | 2, 0]), w(|op| vec![0xC0000000 | op << 18, 0])],
        ),
        f("VOP2", 64, vec![vop2()]),
        f("VOP1", 256, vop1()),
        f("VOPC", 256, vec![vopc()]),
        f(
            "VOP3",
            1024,
            vec![
                w(|op| vec![0xD0000000 | op << 16 | 4, 0x100 | 0x102 << 9 | 0x104 << 18]),
                w(|op| vec![0xD0000000 | op << 16 | 4, 0x100 | 0x102 << 9]),
                w(|op| vec![0xD0000000 | op << 16 | 4, 0x100]),
            ],
        ),
        f(
            "VOP3P",
            128,
            vec![
                w(|op| vec![0xD3800000 | op << 16 | 1 << 14 | 4, 3 << 27 | 0x100 | 0x102 << 9 | 0x104 << 18]),
                w(|op| vec![0xD3800000 | op << 16 | 1 << 14 | 4, 3 << 27 | 0x100 | 0x102 << 9]),
                w(|op| vec![0xD3800000 | op << 16 | 1 << 14 | 4, 3 << 27 | 0x100]),
                w(|op| vec![0xD3800000 | op << 16 | 4, 3 << 27 | 0x100 | 0x102 << 9]),
                w(|op| vec![0xD3800000 | op << 16 | 4, 1 << 27 | 0x100]),
            ],
        ),
        f("FLAT", 128, flat(0, 0)),
        f("SCRATCH", 128, flat(1, 0x7F)),
        f("GLOBAL", 128, flat(2, 0x7F)),
        f("DS", 256, DS_OPERANDS.into_iter().map(|v| w(move |op| vec![0xD8000000 | op << 17, v | 1])).collect()),
        // The second: cache controls (buffer_wbl2, buffer_inv) take no operands, sc1 set.
        f(
            "MUBUF",
            128,
            vec![
                w(|op| vec![0xE0000000 | op << 18, 0x80 << 24 | 1 << 16 | 2 << 8]),
                w(|op| vec![0xE0008000 | op << 18, 0]),
            ],
        ),
        f("MTBUF", 16, vec![w(|op| vec![0xE8000000 | 1 << 23 | op << 15, 0x80 << 24 | 1 << 16 | 2 << 8])]),
    ]);
    out
}

/// The VOP3 / VOP3P operand words, three sources to one.
const VOP3_OPERANDS: [&[u32]; 3] = [&[0x100 | 0x102 << 9 | 0x104 << 18], &[0x100 | 0x102 << 9], &[0x100]];

/// GFX12: SOP*, VOP1/2/C and the VOP3 / VOP3P operand words as GFX9 (VOP3 prefix 110101, VOP3P 11001100); SMEM, DS,
/// the 3-dword memory formats and the dual-issue formats are GFX12's own. Null (124) as an unused SGPR.
fn gfx12_formats() -> Vec<Format> {
    let mut out = sop();
    let mut vop3 = Vec::new();
    // v_cmpx's destination field holds exec_lo.
    for d in [4, 0x7E] {
        for o in VOP3_OPERANDS {
            vop3.push(w(move |op| [&[0xD4000000 | op << 16 | d][..], o].concat()));
        }
    }
    let mut vop3p: Vec<Words> = VOP3_OPERANDS
        .iter()
        .map(|o| -> Words {
            let o0 = o[0];
            w(move |op| vec![0xCC000000 | op << 16 | 1 << 14 | 4, 3 << 27 | o0])
        })
        .collect();
    vop3p.push(w(|op| vec![0xCC000000 | op << 16 | 4, 3 << 27 | 0x100 | 0x102 << 9]));
    vop3p.push(w(|op| vec![0xCC000000 | op << 16 | 4, 1 << 27 | 0x100]));
    let vopd3_x: [[u32; 2]; 3] = [
        [0x108 | 4 << 16 | 5 << 24, 2 | 9 << 8 | 10 << 16 | 7 << 24],
        [0x108 | 4 << 16, 2 | 9 << 8 | 10 << 16 | 7 << 24],
        [0x108, 2 | 9 << 8 | 10 << 16 | 7 << 24],
    ];
    let vopd3_y: [[u32; 2]; 3] = [
        [0x108 | 4 << 16 | 5 << 24, 2 | 9 << 8 | 10 << 16 | 7 << 24],
        [0x108 | 4 << 16 | 5 << 24, 2 | 9 << 8 | 7 << 24],
        [0x108 | 4 << 16 | 5 << 24, 2 | 7 << 24],
    ];
    out.extend([
        // sbase s[2:3], sdata s0, soffset null; then without a base (cache controls), without data either; then with
        // no operand field set (s_dcache_inv).
        f(
            "SMEM",
            64,
            vec![
                w(|op| vec![0xF4000000 | op << 13 | 1, 0xF8000000]),
                w(|op| vec![0xF4000000 | op << 13, 0xF8000000]),
                w(|op| vec![0xF4000000 | op << 13, 0xF8000000]),
                w(|op| vec![0xF4000000 | op << 13, 0]),
            ],
        ),
        // The second: v_fmaak_f64 and v_fmamk_f64 take a 64-bit constant.
        f("VOP2", 64, vec![vop2(), w(|op| vec![op << 25 | 1 << 17 | 2 << 9 | 0x100, 0, 0x3FF00000])]),
        f("VOP1", 256, vop1()),
        f("VOPC", 256, vec![vopc()]),
        f("VOP3", 1024, vop3),
        f("VOP3P", 256, vop3p),
        // opx [25:22], opy [21:17], vsrc1x [16:9], src0x [8:0]; src0y, vsrc1y, vdsty >> 1, vdstx. The other: v_dual_mov.
        // X and Y read different VGPR banks (v3, v1 against v8, v6) and write different parities (v2, v7); the
        // v_dual_mov partner's unused src1 is v0, and so is a one-source operation's.
        f(
            "VOPDX",
            16,
            [(1, 0), (0, 0)]
                .into_iter()
                .map(|(x, y): (u32, u32)| {
                    w(move |op| {
                        vec![0xC8000000 | op << 22 | 8 << 17 | x << 9 | 0x103, 0x108 | y << 9 | 3 << 17 | 2 << 24]
                    })
                })
                .collect(),
        ),
        f(
            "VOPDY",
            32,
            [(0, 6), (0, 0)]
                .into_iter()
                .map(|(x, y): (u32, u32)| {
                    w(move |op| {
                        vec![0xC8000000 | 8 << 22 | op << 17 | x << 9 | 0x103, 0x108 | y << 9 | 3 << 17 | 2 << 24]
                    })
                })
                .collect(),
        ),
        // opx [23:18], opy [17:12], src0x [8:0]; src0y, neg [14:9], vsrc1x, vsrc2x; vdstx, vsrc1y, vsrc2y, vdsty.
        // The operands of v_dual_fma_f32 v2, v3, v4, v5 :: v_dual_fma_f32 v7, v8, v9, v10, the partner v_dual_fma_f32
        // (0x13); then with the unused sources v0.
        f(
            "VOPD3X",
            64,
            vopd3_x
                .into_iter()
                .map(|[a, b]| w(move |op| vec![0xCF000000 | op << 18 | 0x13 << 12 | 0x103, a, b]))
                .collect(),
        ),
        f(
            "VOPD3Y",
            64,
            vopd3_y
                .into_iter()
                .map(|[a, b]| w(move |op| vec![0xCF000000 | 0x13 << 18 | op << 12 | 0x103, a, b]))
                .collect(),
        ),
        // op [25:18]; addr, data0, data1, vdst as GFX9.
        f("DS", 256, DS_OPERANDS.into_iter().map(|v| w(move |op| vec![0xD8000000 | op << 18, v | 1])).collect()),
    ]);
    // [31:24] segment, op [21:14], saddr [6:0] (null: a 64-bit vaddr); vdst [7:0], data [31:24]; vaddr, offset.
    for (seg, name) in ["VFLAT", "VSCRATCH", "VGLOBAL"].into_iter().enumerate() {
        let seg = seg as u32;
        let mut v: Vec<Words> = [4, 2 << 24, 4 | 2 << 24, 0, 4 | 1 << 17, 2 << 24 | 1 << 17, 4 | 2 << 24 | 1 << 17]
            .into_iter()
            .map(|x: u32| w(move |op| vec![0xEC000000 | seg << 24 | op << 14 | 0x7C, x, 6]))
            .collect();
        // Cache controls (global_wb, global_inv): no operands, a device scope.
        v.push(w(move |op| vec![0xEC000000 | seg << 24 | op << 14 | 0x7C, 2 << 18, 0]));
        out.push(f(name, 256, v));
    }
    // soffset [6:0], op [21:14]; vdata [7:0], rsrc [17:9], offen [30]; vaddr, offset (as hipcc's buffer loads).
    out.push(f(
        "VBUFFER",
        256,
        vec![
            w(|op| vec![0xC4000000 | op << 14 | 0x7C, 4 | 4 << 9 | 1 << 23 | 1 << 30, 1]),
            w(|op| vec![0xC4000000 | op << 14 | 0x7C, 4 << 9 | 1 << 23, 1]),
        ],
    ));
    out
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn words(enc: &[u8]) -> Vec<u32> {
    enc.chunks(4)
        .map(|c| {
            let mut b = [0; 4];
            b[..c.len()].copy_from_slice(c);
            u32::from_le_bytes(b)
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// llvm-mc's output of each input (instructions as bytes, one a line), all run in one container: (stdout, stderr,
/// exit status).
fn llvm_mc(image: &str, mcpu: &str, inputs: &[String], dir: &Path) -> Vec<(String, String, i32)> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap_or_else(|e| die(&format!("{}: {e}", dir.display())));
    for (i, input) in inputs.iter().enumerate() {
        crate::util::write(dir.join(format!("{i:06}.in")), input);
    }
    run_cmd(
        Command::new("docker")
            .args(["run", "--rm", "--user", &owner(), "--entrypoint", "bash", "-v"])
            .arg(format!("{}:/w", dir.display()))
            .args([
                image,
                "-c",
                r#"for f in /w/*.in; do
  /opt/rocm/llvm/bin/llvm-mc -arch=amdgcn -mcpu="$0" --disassemble --show-encoding < "$f" > "${f%.in}.out" 2> "${f%.in}.err"
  echo $? > "${f%.in}.rc"
done"#,
                mcpu,
            ]),
    );
    let out = (0..inputs.len())
        .map(|i| {
            let file = |ext: &str| read(dir.join(format!("{i:06}.{ext}")));
            (file("out"), file("err"), file("rc").trim().parse().unwrap_or(-1))
        })
        .collect();
    let _ = std::fs::remove_dir_all(dir);
    out
}

/// The line of instruction bytes `b`, each followed by two s_endpgm (`trailer`).
fn line(b: &[u8], trailer: &[u8]) -> String {
    let all = [b, trailer, trailer].concat();
    all.iter().map(|x| format!("0x{x:02x}")).collect::<Vec<_>>().join(" ")
}

/// A disassembled instruction: its mnemonic (encoding suffix removed), the dual-issue Y mnemonic, the encoding and
/// llvm-mc's text.
#[derive(Clone)]
struct Got {
    name: String,
    y: Option<String>,
    enc: Vec<u8>,
    text: String,
}

/// The instruction llvm-mc printed on `line` with its encoding.
fn parse(line: &str) -> Option<(String, String, Vec<u8>)> {
    let m = re(r"^\s*([a-z_0-9]+)\b(.*?);\s*encoding:\s*\[([^\]]*)\]").captures(line)?;
    let enc = m[3]
        .split(',')
        .map(|x| {
            let x = x.trim();
            let x = x.strip_prefix("0x").or_else(|| x.strip_prefix("0X")).unwrap_or(x);
            u8::from_str_radix(x, 16).unwrap_or_else(|_| die(&format!("llvm-mc encoding {:?}", &m[3])))
        })
        .collect();
    Some((m[1].to_string(), m[2].to_string(), enc))
}

fn strip_suffix(name: &str) -> String {
    re(r"_(e32|e64|e64_dpp|sdwa|dpp)$").replace(name, "").into_owned()
}

/// `text` with register numbers and integer values as placeholders: forms differing only in those are one form.
fn normalized(text: &str) -> String {
    let t = re(r"\b([vsa]|ttmp)\[\d+:\d+\]").replace_all(text, "${1}[]");
    let t = re(r"\b([vsa]|ttmp)\d+\b").replace_all(&t, "${1}");
    // An integer (decimal, 0x hex), maybe negative, neither after nor before a word character or `.`: N.
    let c: Vec<char> = t.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if i == 0 || !word(c[i - 1]) {
            let mut j = i;
            if c[j] == '-' {
                j += 1;
            }
            let end = if j + 2 < c.len() + 1
                && c.get(j) == Some(&'0')
                && c.get(j + 1) == Some(&'x')
                && c.get(j + 2).is_some_and(|c| c.is_ascii_hexdigit())
            {
                let mut k = j + 2;
                while k < c.len() && c[k].is_ascii_hexdigit() {
                    k += 1;
                }
                Some(k)
            } else if c.get(j).is_some_and(|c| c.is_ascii_digit()) {
                let mut k = j;
                while k < c.len() && c[k].is_ascii_digit() {
                    k += 1;
                }
                Some(k)
            } else {
                None
            };
            if let Some(k) = end
                && (k == c.len() || !word(c[k]))
            {
                out.push('N');
                i = k;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

const VOP_SHORT: [&str; 3] = ["VOP1", "VOP2", "VOPC"];
/// Row and bank masks all, quad_perm:[0,1,2,3].
const DPP16: u32 = 0xFF0000E4;
/// dpp8:[0,1,2,3,4,5,6,7], src0 v0.
const DPP8: u32 = 0o76543210 << 8;

/// The words with the VOP src0 field set to src0: word 0 of VOP1/2/C, word 1 of VOP3/VOP3P.
fn with_src0(fmt: &str, words: &[u32], src0: u32) -> Vec<u32> {
    let k = if VOP_SHORT.contains(&fmt) { 0 } else { 1 };
    let mut out = words.to_vec();
    out[k] = out[k] & !0x1FF | src0;
    out
}

/// The forms tried for each opcode's encoding: any one bit flipped (clamp, omod, abs / neg, op_sel, a memory
/// instruction's flags and offsets, other registers and operand kinds), and a VOP1/2/C/3/3P one with its src0
/// replaced by a literal, inline constants and SGPRs, and as SDWA (GFX9), DPP16 or DPP8 (GFX12) with any one bit of
/// that word flipped too.
fn candidates(fmt: &str, enc: &[u8], gfx12: bool) -> Vec<Vec<u32>> {
    let words = words(enc);
    let mut out = Vec::new();
    for i in 0..words.len() {
        for bit in 0..32 {
            let mut v = words.clone();
            v[i] ^= 1 << bit;
            out.push(v);
        }
    }
    if !VOP_SHORT.contains(&fmt) && fmt != "VOP3" && fmt != "VOP3P" {
        return out;
    }
    // A VOP2 with a constant (v_fmaak) keeps it after the extra word.
    let k = if VOP_SHORT.contains(&fmt) { 1 } else { 2 };
    let (head, tail) = words.split_at(k.min(words.len()));
    for src0 in [0x80, 0x81, 0xC1, 0xF0, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0x02, 0x6A, 0x7C, 0x7E] {
        out.push([with_src0(fmt, head, src0), tail.to_vec()].concat());
    }
    out.push([with_src0(fmt, head, 0xFF), vec![0x3FC00000], tail.to_vec()].concat());
    let mut extra = if gfx12 { vec![(0xFA, DPP16), (0xE9, DPP8), (0xEA, DPP8)] } else { vec![(0xFA, DPP16)] };
    if !gfx12 && VOP_SHORT.contains(&fmt) {
        extra.push((0xF9, 0));
    }
    for (src0, word) in extra {
        let base = with_src0(fmt, head, src0);
        out.push([base.clone(), vec![word], tail.to_vec()].concat());
        for bit in 0..32 {
            out.push([base.clone(), vec![word ^ 1 << bit], tail.to_vec()].concat());
        }
    }
    out
}

/// Each opcode's first decoded encoding is the generated tables' and lists' source.
struct Arch {
    tables: Vec<(&'static str, Vec<String>)>,
    found_as: OrdMap<(&'static str, u32), Got>,
}

fn generate(image: &str, mcpu: &str, tmp: &Path) -> Arch {
    let gfx12 = mcpu.starts_with("gfx12");
    let formats = if gfx12 { gfx12_formats() } else { gfx9() };
    // llvm-mc reads its input as one stream: an instruction that takes a literal would take the next line's first
    // words. Each instruction is followed by two s_endpgm, which such an instruction takes instead (a 64-bit literal
    // both), and matched any way.
    let trailer = (if gfx12 { 0xBFB00000u32 } else { 0xBF810000 }).to_le_bytes();
    let (mut lines, mut keys) = (Vec::new(), Vec::new());
    for fmt in &formats {
        for op in 0..fmt.n {
            for v in &fmt.variants {
                let b = bytes(&v(op));
                lines.push(line(&b, &trailer));
                keys.push((fmt.name, op, b));
            }
        }
    }
    let (out, err, rc) = llvm_mc(image, mcpu, &[lines.join("\n") + "\n"], tmp).remove(0);
    let mut names: HashMap<Vec<u8>, Got> = HashMap::new();
    let dual = re(r"::\s*([a-z_0-9]+)");
    for l in out.lines() {
        if let Some((name, rest, enc)) = parse(l) {
            let y = dual.captures(&rest).map(|m| m[1].to_string());
            let text = l.split(';').next().unwrap_or("").trim().to_string();
            names.entry(enc.clone()).or_insert(Got { name: strip_suffix(&name), y, enc, text });
        }
    }

    // llvm-mc reports each rejected word as a warning and still succeeds; a failure or a near-empty table means the
    // disassembler did not run as expected (each architecture has over a thousand opcodes).
    const MIN_OPCODES: usize = 1000;
    let (mut tables, mut found_as) = (Vec::new(), OrdMap::default());
    for fmt in &formats {
        // None: llvm-mc named no Y operation of a dual-issue instruction.
        let mut row: Vec<Option<String>> = vec![Some(String::new()); fmt.n as usize];
        for (f, op, b) in &keys {
            if f != &fmt.name {
                continue;
            }
            let cell = &mut row[*op as usize];
            if cell.as_ref().is_some_and(|c| !c.is_empty()) {
                continue;
            }
            let got = names
                .get(b)
                .or_else(|| names.get(&[&b[..], &trailer].concat()))
                .or_else(|| names.get(&[&b[..], &trailer, &trailer].concat()));
            *cell = match got {
                Some(g) if fmt.name.starts_with("VOPD") && fmt.name.ends_with('Y') => g.y.clone(),
                Some(g) => Some(g.name.clone()),
                None => Some(String::new()),
            };
            if let Some(g) = got {
                found_as.insert((fmt.name, *op), g.clone());
            }
        }
        tables.push((fmt.name, row.into_iter().map(|c| c.unwrap_or_else(|| "None".into())).collect::<Vec<_>>()));
    }
    let found = tables.iter().flat_map(|(_, r)| r).filter(|x| !x.is_empty()).count();
    if rc != 0 || found < MIN_OPCODES {
        let tail: String = err.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect();
        die(&format!(
            "gen-isa: llvm-mc exited with {rc} and named {found} opcodes for {mcpu} (expected {MIN_OPCODES} or more):\n{tail}"
        ));
    }
    Arch { tables, found_as }
}

/// Every form of an instruction the opcodes' encodings reach (`candidates`): format, opcode, encoding, text.
fn variant_forms(image: &str, mcpu: &str, arch: &Arch, tmp: &Path) -> Vec<(&'static str, u32, Vec<u8>, String)> {
    let gfx12 = mcpu.starts_with("gfx12");
    let trailer = (if gfx12 { 0xBFB00000u32 } else { 0xBF810000 }).to_le_bytes();
    let mut lines = Vec::new();
    for ((fmt, _), got) in arch.found_as.iter() {
        for words in candidates(fmt, &got.enc, gfx12) {
            lines.push(line(&bytes(&words), &trailer));
        }
    }
    // llvm-mc decodes the lines as one stream, so the forms are read back from its output, each with the encoding it
    // printed; the input goes in chunks to bound its memory.
    let chunks: Vec<String> = lines.chunks(4096).map(|c| c.join("\n") + "\n").collect();
    let mut seen: OrdMap<String, (Vec<u8>, String)> = OrdMap::default();
    for (out, _, _) in llvm_mc(image, mcpu, &chunks, tmp) {
        for l in out.lines() {
            let Some((name, _, enc)) = parse(l) else { continue };
            if name == "s_endpgm" {
                continue;
            }
            let text = l.split(';').next().unwrap_or("").trim().to_string();
            if text.contains("Invalid") {
                continue;
            }
            seen.set_default(normalized(&text), (enc, text));
        }
    }
    let mut names_of: HashMap<&str, (&'static str, u32)> = HashMap::new();
    for ((fmt, op), got) in arch.found_as.iter() {
        names_of.entry(got.name.as_str()).or_insert((fmt, *op));
    }
    seen.iter()
        .map(|(_, (enc, text))| {
            let name = strip_suffix(text.split(' ').next().unwrap_or(""));
            let (fmt, op) = names_of.get(name.as_str()).copied().unwrap_or(("?", 0));
            (fmt, op, enc.clone(), text.clone())
        })
        .collect()
}

/// Writes `text` to `path` through a temporary file beside it, mode 644.
fn replace(path: &Path, text: &str) {
    let tmp = path.with_extension("gen-isa.tmp");
    crate::util::write(&tmp, text);
    std::fs::rename(&tmp, path).unwrap_or_else(|e| die(&format!("{}: {e}", path.display())));
}

pub fn run(args: &[&str]) {
    let image = image(args);
    let root = root();
    let tables_dir = root.join("crates/zlocm-isa/src/tables");
    std::fs::create_dir_all(&tables_dir).unwrap_or_else(|e| die(&format!("{}: {e}", tables_dir.display())));
    let tmp = root.join("target/xtask/gen-isa");
    for mcpu in ["gfx950", "gfx1250"] {
        let arch = generate(&image, mcpu, &tmp);
        let head = |c: &str| {
            format!("{c} Generated by `cargo xtask gen-isa` from llvm-mc -mcpu={mcpu} (ROCm). Do not edit.\n")
        };

        let mut t = head("//")
            + "// Mnemonic of each opcode per encoding format; \"\" where the disassembler rejects the opcode.\n\n";
        for (fmt, row) in &arch.tables {
            t += &format!("pub static {fmt}: [&str; {}] = [\n", row.len());
            for c in row.chunks(4) {
                t += &format!("    {}\n", c.iter().map(|x| format!("\"{x}\",")).collect::<Vec<_>>().join(" "));
            }
            t += "];\n\n";
        }

        let mut e = head("#") + "# One instruction of each opcode: format, opcode, bytes, llvm-mc's text.\n";
        for ((fmt, op), got) in arch.found_as.iter() {
            e += &format!("{fmt} {op} {} {}\n", hex(&got.enc), got.text);
        }

        let mut v = head("#")
            + "# Each form of an instruction the opcodes' encodings reach: format, opcode, bytes, llvm-mc's text.\n";
        for (fmt, op, enc, text) in variant_forms(&image, mcpu, &arch, &tmp) {
            v += &format!("{fmt} {op} {} {text}\n", hex(&enc));
        }

        replace(&tables_dir.join(format!("{mcpu}.rs")), &t);
        crate::util::rustfmt(&[tables_dir.join(format!("{mcpu}.rs"))], &[]);
        replace(&root.join(format!("tests/data/{mcpu}/opcodes.txt")), &e);
        replace(&root.join(format!("tests/data/{mcpu}/forms.txt")), &v);
        let count =
            arch.tables.iter().flat_map(|(_, r)| r).filter(|x| x.starts_with(|c: char| c.is_ascii_lowercase())).count();
        println!("{mcpu}: {count} opcodes");
    }
}
