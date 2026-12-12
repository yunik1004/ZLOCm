#!/usr/bin/env python3
"""Adds names to the implemented list (the first) of zlocm-hip's hip_entry_points!: tools/implement.py hipFoo ..."""
import pathlib, re, sys

p = pathlib.Path(__file__).resolve().parent.parent / "crates/zlocm-hip/src/lib.rs"
s = p.read_text()
m = re.search(r"hip_entry_points!\(\s*\[([\w\s,]*)\],\s*(?://[^\n]*\s*)*\[([\w\s,]*)\]", s)
if not m:
    sys.exit(f"{p}: no hip_entry_points!([implemented, ...], [unsupported, ...]) found")
listed = lambda g: {x.strip() for x in m.group(g).split(",") if x.strip()}
if clash := listed(2) & set(sys.argv[1:]):
    sys.exit(f"in the unsupported list already: {', '.join(sorted(clash))}")
names = sorted(listed(1) | set(sys.argv[1:]))
p.write_text(s[: m.start(1)] + "\n" + "".join(f"        {n},\n" for n in names) + "    " + s[m.end(1) :])
