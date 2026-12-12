#!/usr/bin/env python3
"""Opcode tables of one architecture, read from ROCm's own disassembler.

Run by tools/gen-isa.sh inside a ROCm image. For every opcode of every encoding format it builds one instruction
word with fixed, valid operand fields, disassembles all of them with llvm-mc, and prints a Rust table per format:
the mnemonic of each opcode, "" where llvm-mc rejects it. GFX9 targets (gfx950) and GFX12 targets (gfx1250) have
formats of their own; a dual-issue format (VOPD, VOPD3) has a table for each of its two operations (X, Y), the
other one a v_dual_mov_b32. Usage: gen-isa.py MCPU
"""
import re, subprocess, sys

mcpu = sys.argv[1]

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
    "FLAT": (128, *(lambda op, v=v: [0xDC000000 | 0 << 14 | op << 18, v] for v in [4 << 24, 2 << 8, 4 << 24 | 2 << 8])),
    "SCRATCH": (128, *(lambda op, v=v: [0xDC000000 | 1 << 14 | op << 18, 0x7F << 16 | v]
                       for v in [4 << 24, 2 << 8, 4 << 24 | 2 << 8])),
    "GLOBAL": (128, *(lambda op, v=v: [0xDC000000 | 2 << 14 | op << 18, 0x7F << 16 | v]
                      for v in [4 << 24, 2 << 8, 4 << 24 | 2 << 8])),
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
    # sbase s[2:3], sdata s0, soffset null; then without a base (cache controls), without data either.
    "SMEM": (64, lambda op: [0xF4000000 | op << 13 | 0 << 6 | 1, 0xF8000000],
             lambda op: [0xF4000000 | op << 13 | 0 << 6, 0xF8000000],
             lambda op: [0xF4000000 | op << 13, 0xF8000000]),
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
        names.setdefault(enc, [re.sub(r"_(e32|e64|e64_dpp|sdwa|dpp)$", "", m.group(1)), y and y.group(1)])

# llvm-mc reports each rejected word as a warning and still succeeds; a failure or a near-empty table means the
# disassembler did not run as expected (each architecture has over a thousand opcodes).
MIN_OPCODES = 1000
tables = {}
for fmt, (n, *_) in FORMATS.items():
    row = [""] * n
    for f, op, b in keys:
        if f == fmt and not row[op]:
            got = names.get(b) or names.get(b + TRAILER) or names.get(b + 2 * TRAILER)
            row[op] = (got[1] if fmt.endswith("Y") and fmt.startswith("VOPD") else got[0]) if got else ""
    tables[fmt] = row
found = sum(1 for row in tables.values() for x in row if x)
if run.returncode != 0 or found < MIN_OPCODES:
    sys.exit(f"gen-isa.py: llvm-mc exited with {run.returncode} and named {found} opcodes for {mcpu} "
             f"(expected {MIN_OPCODES} or more):\n{run.stderr[-2000:]}")

print(f"// Generated by tools/gen-isa.sh from llvm-mc -mcpu={mcpu} (ROCm). Do not edit.")
print("// Mnemonic of each opcode per encoding format; \"\" where the disassembler rejects the opcode.\n")
for fmt, row in tables.items():
    n = len(row)
    print(f"pub static {fmt}: [&str; {n}] = [")
    for i in range(0, n, 4):
        print("    " + " ".join(f'"{x}",' for x in row[i:i + 4]))
    print("];\n")
