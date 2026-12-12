#!/usr/bin/env python3
"""Opcode tables of one architecture, read from ROCm's own disassembler.

Run by tools/gen-isa.sh inside a ROCm image. For every opcode of every encoding format it builds one instruction
word with fixed, valid operand fields, disassembles all of them with llvm-mc, and prints a Rust table per format:
the mnemonic of each opcode, "" where llvm-mc rejects it. GFX9 targets (gfx950) and GFX12 targets (gfx1250) have
formats of their own; a dual-issue format (VOPD, VOPD3) has a table for each of its two operations (X, Y), the
other one a v_dual_mov_b32. With --encodings it prints instead one instruction of each opcode: its format, opcode,
bytes (hex) and llvm-mc's text; with --variants every form of an instruction those encodings reach (below).
Usage: gen-isa.py MCPU [--encodings | --variants]
"""
import re, subprocess, sys

mcpu = sys.argv[1]
encodings = sys.argv[2:] == ["--encodings"]
forms = sys.argv[2:] == ["--variants"]

# format: (opcode count, words(op) -> list of 32-bit words, ...). Operand fields s0/s4/s6, v0/v2/v4 are valid for any
# width; an opcode whose first variant is rejected (an unused field set, say) is tried with the next.
GFX9 = {
    "SOP2": (128, lambda op: [0x80000000 | op << 23 | 0 << 16 | 6 << 8 | 4]),
    "SOPK": (32, lambda op: [0xB0000000 | op << 23 | 0 << 16 | 0x10]),
    "SOP1": (256, lambda op: [0xBE800000 | op << 8 | 4], lambda op: [0xBE800000 | op << 8]),
    "SOPC": (128, lambda op: [0xBF000000 | op << 16 | 6 << 8 | 4]),
    "SOPP": (128, lambda op: [0xBF800000 | op << 16]),
    # The second: s_memtime and the cache controls take no base, s_dcache_inv no destination either.
    "SMEM": (256, lambda op: [0xC0000000 | op << 18 | 1 << 17 | 0 << 6 | 2, 0], lambda op: [0xC0000000 | op << 18, 0]),
    "VOP2": (64, lambda op: [op << 25 | 1 << 17 | 2 << 9 | 0x100]),
    # The second: v_nop takes no operands, every field zero.
    "VOP1": (256, lambda op: [0x7E000000 | 1 << 17 | op << 9 | 0x100], lambda op: [0x7E000000 | op << 9]),
    "VOPC": (256, lambda op: [0x7C000000 | op << 17 | 2 << 9 | 0x100]),
    "VOP3": (1024, lambda op: [0xD0000000 | op << 16 | 4, 0x100 | 0x102 << 9 | 0x104 << 18],
             lambda op: [0xD0000000 | op << 16 | 4, 0x100 | 0x102 << 9],
             lambda op: [0xD0000000 | op << 16 | 4, 0x100]),
    "VOP3P": (128, lambda op: [0xD3800000 | op << 16 | 1 << 14 | 4, 3 << 27 | 0x100 | 0x102 << 9 | 0x104 << 18],
              lambda op: [0xD3800000 | op << 16 | 1 << 14 | 4, 3 << 27 | 0x100 | 0x102 << 9],
              lambda op: [0xD3800000 | op << 16 | 1 << 14 | 4, 3 << 27 | 0x100],
              lambda op: [0xD3800000 | op << 16 | 4, 3 << 27 | 0x100 | 0x102 << 9],
              lambda op: [0xD3800000 | op << 16 | 4, 1 << 27 | 0x100]),
    # The last: loads to LDS, which have neither destination nor data.
    "FLAT": (128, *(lambda op, v=v: [0xDC000000 | 0 << 14 | op << 18, v] for v in [4 << 24, 2 << 8, 4 << 24 | 2 << 8, 0])),
    "SCRATCH": (128, *(lambda op, v=v: [0xDC000000 | 1 << 14 | op << 18, 0x7F << 16 | v]
                       for v in [4 << 24, 2 << 8, 4 << 24 | 2 << 8, 0])),
    "GLOBAL": (128, *(lambda op, v=v: [0xDC000000 | 2 << 14 | op << 18, 0x7F << 16 | v]
                      for v in [4 << 24, 2 << 8, 4 << 24 | 2 << 8, 0])),
    "DS": (256, *(lambda op, v=v: [0xD8000000 | op << 17, v | 1] for v in [
        4 << 24, 2 << 8, 2 << 8 | 3 << 16, 4 << 24 | 2 << 8, 4 << 24 | 2 << 8 | 3 << 16, 0])),
    # The second: cache controls (buffer_wbl2, buffer_inv) take no operands, sc1 set.
    "MUBUF": (128, lambda op: [0xE0000000 | op << 18, 0x80 << 24 | 1 << 16 | 2 << 8 | 0],
              lambda op: [0xE0008000 | op << 18, 0]),
    "MTBUF": (16, lambda op: [0xE8000000 | 1 << 23 | op << 15, 0x80 << 24 | 1 << 16 | 2 << 8 | 0]),
}

# GFX12: SOP*, VOP1/2/C and the VOP3 / VOP3P operand words as GFX9 (VOP3 prefix 110101, VOP3P 11001100); SMEM,
# DS, the 3-dword memory formats and the dual-issue formats are GFX12's own. Null (124) as an unused SGPR.
VOP3_OPERANDS = [[0x100 | 0x102 << 9 | 0x104 << 18], [0x100 | 0x102 << 9], [0x100]]
GFX12 = {
    "SOP2": GFX9["SOP2"],
    "SOPK": GFX9["SOPK"],
    "SOP1": GFX9["SOP1"],
    "SOPC": GFX9["SOPC"],
    "SOPP": GFX9["SOPP"],
    # sbase s[2:3], sdata s0, soffset null; then without a base (cache controls), without data either; then with no
    # operand field set (s_dcache_inv).
    "SMEM": (64, lambda op: [0xF4000000 | op << 13 | 0 << 6 | 1, 0xF8000000],
             lambda op: [0xF4000000 | op << 13 | 0 << 6, 0xF8000000],
             lambda op: [0xF4000000 | op << 13, 0xF8000000],
             lambda op: [0xF4000000 | op << 13, 0]),
    # The second: v_fmaak_f64 and v_fmamk_f64 take a 64-bit constant.
    "VOP2": (64, *GFX9["VOP2"][1:], lambda op: [op << 25 | 1 << 17 | 2 << 9 | 0x100, 0, 0x3FF00000]),
    "VOP1": GFX9["VOP1"],
    "VOPC": GFX9["VOPC"],
    # v_cmpx's destination field holds exec_lo.
    "VOP3": (1024, *(lambda op, o=o, d=d: [0xD4000000 | op << 16 | d, *o] for d in [4, 0x7E] for o in VOP3_OPERANDS)),
    "VOP3P": (256, *(lambda op, o=o: [0xCC000000 | op << 16 | 1 << 14 | 4, 3 << 27 | o[0]] for o in VOP3_OPERANDS),
              lambda op: [0xCC000000 | op << 16 | 4, 3 << 27 | 0x100 | 0x102 << 9],
              lambda op: [0xCC000000 | op << 16 | 4, 1 << 27 | 0x100]),
    # opx [25:22], opy [21:17], vsrc1x [16:9], src0x [8:0]; src0y, vsrc1y, vdsty >> 1, vdstx. The other: v_dual_mov.
    # X and Y read different VGPR banks (v3, v1 against v8, v6) and write different parities (v2, v7); the
    # v_dual_mov partner's unused src1 is v0, and so is a one-source operation's.
    "VOPDX": (16, *(lambda op, x=x, y=y: [0xC8000000 | op << 22 | 8 << 17 | x << 9 | 0x103,
                                          0x108 | y << 9 | 3 << 17 | 2 << 24] for x, y in [(1, 0), (0, 0)])),
    "VOPDY": (32, *(lambda op, x=x, y=y: [0xC8000000 | 8 << 22 | op << 17 | x << 9 | 0x103,
                                          0x108 | y << 9 | 3 << 17 | 2 << 24] for x, y in [(0, 6), (0, 0)])),
    # opx [23:18], opy [17:12], src0x [8:0]; src0y, neg [14:9], vsrc1x, vsrc2x; vdstx, vsrc1y, vsrc2y, vdsty.
    # The operands of v_dual_fma_f32 v2, v3, v4, v5 :: v_dual_fma_f32 v7, v8, v9, v10, the partner v_dual_fma_f32
    # (0x13); then with the unused sources v0.
    "VOPD3X": (64, *(lambda op, w=w: [0xCF000000 | op << 18 | 0x13 << 12 | 0x103, *w] for w in [
        [0x108 | 4 << 16 | 5 << 24, 2 | 9 << 8 | 10 << 16 | 7 << 24],
        [0x108 | 4 << 16, 2 | 9 << 8 | 10 << 16 | 7 << 24],
        [0x108, 2 | 9 << 8 | 10 << 16 | 7 << 24]])),
    "VOPD3Y": (64, *(lambda op, w=w: [0xCF000000 | 0x13 << 18 | op << 12 | 0x103, *w] for w in [
        [0x108 | 4 << 16 | 5 << 24, 2 | 9 << 8 | 10 << 16 | 7 << 24], [0x108 | 4 << 16 | 5 << 24, 2 | 9 << 8 | 7 << 24],
        [0x108 | 4 << 16 | 5 << 24, 2 | 7 << 24]])),
    # op [25:18]; addr, data0, data1, vdst as GFX9.
    "DS": (256, *(lambda op, v=v: [0xD8000000 | op << 18, v | 1] for v in [
        4 << 24, 2 << 8, 2 << 8 | 3 << 16, 4 << 24 | 2 << 8, 4 << 24 | 2 << 8 | 3 << 16, 0])),
    # [31:24] segment, op [21:14], saddr [6:0] (null: a 64-bit vaddr); vdst [7:0], data [31:24]; vaddr, offset.
    **{name: (256, *(lambda op, seg=seg, w=w: [0xEC000000 | seg << 24 | op << 14 | 0x7C, w, 6]
                     for w in [4, 2 << 24, 4 | 2 << 24, 0, 4 | 1 << 17, 2 << 24 | 1 << 17, 4 | 2 << 24 | 1 << 17]),
                 # Cache controls (global_wb, global_inv): no operands, a device scope.
                 lambda op, seg=seg: [0xEC000000 | seg << 24 | op << 14 | 0x7C, 2 << 18, 0])
       for seg, name in enumerate(["VFLAT", "VSCRATCH", "VGLOBAL"])},
    # soffset [6:0], op [21:14]; vdata [7:0], rsrc [17:9], offen [30]; vaddr, offset (as hipcc's buffer loads).
    "VBUFFER": (256, lambda op: [0xC4000000 | op << 14 | 0x7C, 4 | 4 << 9 | 1 << 23 | 1 << 30, 1],
                lambda op: [0xC4000000 | op << 14 | 0x7C, 4 << 9 | 1 << 23, 1]),
}
FORMATS = GFX12 if mcpu.startswith("gfx12") else GFX9

# llvm-mc reads its input as one stream: an instruction that takes a literal would take the next line's first
# words. Each instruction is followed by two s_endpgm, which such an instruction takes instead (a 64-bit literal
# both), and matched any way.
TRAILER = (0xBFB00000 if FORMATS is GFX12 else 0xBF810000).to_bytes(4, "little")
lines, keys = [], []
for fmt, (n, *variants) in FORMATS.items():
    for op in range(n):
        for words in variants:
            b = b"".join(w.to_bytes(4, "little") for w in words(op))
            lines.append(" ".join(f"0x{x:02x}" for x in b + 2 * TRAILER))
            keys.append((fmt, op, b))
run = subprocess.run(
    ["/opt/rocm/llvm/bin/llvm-mc", "-arch=amdgcn", f"-mcpu={mcpu}", "--disassemble", "--show-encoding"],
    input="\n".join(lines) + "\n", capture_output=True, text=True,
)
out = run.stdout
names = {}
for line in out.splitlines():
    m = re.match(r"\s*([a-z_0-9]+)\b(.*?);\s*encoding:\s*\[([^\]]*)\]", line)
    if m:
        enc = bytes(int(x, 16) for x in m.group(3).split(","))
        # A dual-issue instruction: both mnemonics, X :: Y.
        y = re.search(r"::\s*([a-z_0-9]+)", m.group(2))
        names.setdefault(enc, [re.sub(r"_(e32|e64|e64_dpp|sdwa|dpp)$", "", m.group(1)), y and y.group(1),
                               enc, line.split(";")[0].strip()])

# llvm-mc reports each rejected word as a warning and still succeeds; a failure or a near-empty table means the
# disassembler did not run as expected (each architecture has over a thousand opcodes).
MIN_OPCODES = 1000
tables, found_as = {}, {}
for fmt, (n, *_) in FORMATS.items():
    row = [""] * n
    for f, op, b in keys:
        if f == fmt and not row[op]:
            got = names.get(b) or names.get(b + TRAILER) or names.get(b + 2 * TRAILER)
            row[op] = (got[1] if fmt.endswith("Y") and fmt.startswith("VOPD") else got[0]) if got else ""
            if got:
                found_as[fmt, op] = got
    tables[fmt] = row
found = sum(1 for row in tables.values() for x in row if x)
if run.returncode != 0 or found < MIN_OPCODES:
    sys.exit(f"gen-isa.py: llvm-mc exited with {run.returncode} and named {found} opcodes for {mcpu} "
             f"(expected {MIN_OPCODES} or more):\n{run.stderr[-2000:]}")

# The forms --variants lists: each opcode's encoding with any one bit flipped (clamp, omod, abs / neg, op_sel, a
# memory instruction's flags and offsets, other registers and operand kinds), and a VOP1/2/C/3/3P one with its
# src0 replaced by a literal, inline constants and SGPRs, and as SDWA (GFX9), DPP16 or DPP8 (GFX12) with any one bit
# of that word flipped too. Forms that differ only in register numbers and integer values are one form.
VOP_SHORT = ("VOP1", "VOP2", "VOPC")
DPP16 = 0xFF0000E4  # row and bank masks all, quad_perm:[0,1,2,3]
DPP8 = 0o76543210 << 8  # dpp8:[0,1,2,3,4,5,6,7], src0 v0


def with_src0(fmt, words, src0):
    """The words with the VOP src0 field set to src0: word 0 of VOP1/2/C, word 1 of VOP3/VOP3P."""
    k = 0 if fmt in VOP_SHORT else 1
    return words[:k] + [words[k] & ~0x1FF | src0] + words[k + 1:]


def candidates(fmt, enc):
    words = [int.from_bytes(enc[i:i + 4], "little") for i in range(0, len(enc), 4)]
    for w in range(len(words)):
        for bit in range(32):
            yield words[:w] + [words[w] ^ 1 << bit] + words[w + 1:]
    if fmt not in VOP_SHORT + ("VOP3", "VOP3P"):
        return
    # A VOP2 with a constant (v_fmaak) keeps it after the extra word.
    k = 1 if fmt in VOP_SHORT else 2
    head, tail = words[:k], words[k:]
    for src0 in [0x80, 0x81, 0xC1, 0xF0, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0x02, 0x6A, 0x7C, 0x7E]:
        yield with_src0(fmt, head, src0) + tail
    yield with_src0(fmt, head, 0xFF) + [0x3FC00000] + tail
    gfx12 = FORMATS is GFX12
    extra = [(0xFA, DPP16), (0xE9, DPP8), (0xEA, DPP8)] if gfx12 else [(0xFA, DPP16)]
    if not gfx12 and fmt in VOP_SHORT:
        extra.append((0xF9, 0))
    for src0, word in extra:
        base = with_src0(fmt, head, src0)
        yield base + [word] + tail
        for bit in range(32):
            yield base + [word ^ 1 << bit] + tail


def normalized(text):
    text = re.sub(r"\b([vsa]|ttmp)\[\d+:\d+\]", r"\1[]", text)
    text = re.sub(r"\b([vsa]|ttmp)\d+\b", r"\1", text)
    return re.sub(r"(?<![\w.])-?(0x[0-9a-fA-F]+|\d+)(?![\w.])", "N", text)


def variant_forms():
    lines = []
    for (fmt, _), (_, _, enc, _) in found_as.items():
        for words in candidates(fmt, enc):
            b = b"".join(w.to_bytes(4, "little") for w in words)
            lines.append(" ".join(f"0x{x:02x}" for x in b + 2 * TRAILER))
    seen = {}
    # llvm-mc decodes the lines as one stream, so the forms are read back from its output, each with the encoding it
    # printed; the input goes in chunks to bound its memory.
    for start in range(0, len(lines), 4096):
        chunk = lines[start:start + 4096]
        out = subprocess.run(
            ["/opt/rocm/llvm/bin/llvm-mc", "-arch=amdgcn", f"-mcpu={mcpu}", "--disassemble", "--show-encoding"],
            input="\n".join(chunk) + "\n", capture_output=True, text=True,
        ).stdout
        for line in out.splitlines():
            m = re.match(r"\s*([a-z_0-9]+)\b(.*?);\s*encoding:\s*\[([^\]]*)\]", line)
            if not m or m.group(1) == "s_endpgm":
                continue
            text = line.split(";")[0].strip()
            if "Invalid" in text:
                continue
            key = normalized(text)
            if key not in seen:
                enc = bytes(int(x, 16) for x in m.group(3).split(","))
                seen[key] = (enc, text)
    names_of = {}
    for (fmt, op), got in found_as.items():
        names_of.setdefault(got[0], (fmt, op))
    for enc, text in seen.values():
        name = re.sub(r"_(e32|e64|e64_dpp|sdwa|dpp)$", "", text.split(" ")[0])
        fmt, op = names_of.get(name, ("?", 0))
        yield fmt, op, enc, text


if forms:
    print(f"# Generated by tools/gen-isa.sh from llvm-mc -mcpu={mcpu} (ROCm). Do not edit.")
    print("# Each form of an instruction the opcodes' encodings reach: format, opcode, bytes, llvm-mc's text.")
    for fmt, op, enc, text in variant_forms():
        print(f"{fmt} {op} {enc.hex()} {text}")
    sys.exit()

if encodings:
    print(f"# Generated by tools/gen-isa.sh from llvm-mc -mcpu={mcpu} (ROCm). Do not edit.")
    print("# One instruction of each opcode: format, opcode, bytes, llvm-mc's text.")
    for (fmt, op), (_, _, enc, text) in found_as.items():
        print(f"{fmt} {op} {enc.hex()} {text}")
    sys.exit()

print(f"// Generated by tools/gen-isa.sh from llvm-mc -mcpu={mcpu} (ROCm). Do not edit.")
print("// Mnemonic of each opcode per encoding format; \"\" where the disassembler rejects the opcode.\n")
for fmt, row in tables.items():
    n = len(row)
    print(f"pub static {fmt}: [&str; {n}] = [")
    for i in range(0, n, 4):
        print("    " + " ".join(f'"{x}",' for x in row[i:i + 4]))
    print("];\n")
