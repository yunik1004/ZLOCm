#!/usr/bin/env python3
"""Adds names to the implemented list of zlocm-hip's hip_entry_points!: tools/implement.py hipFoo hipBar ..."""
import re, sys, pathlib
p = pathlib.Path(__file__).parent.parent / "crates/zlocm-hip/src/lib.rs"
s = p.read_text()
m = re.search(r"hip_entry_points!\(\[(.*?)\]\);", s, re.S)
names = sorted({x.strip() for x in m.group(1).split(",") if x.strip()} | set(sys.argv[1:]))
p.write_text(s[: m.start()] + "hip_entry_points!([\n" + "".join(f"    {n},\n" for n in names) + "]);" + s[m.end():])
