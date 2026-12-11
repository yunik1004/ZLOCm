#!/usr/bin/env python3
"""Prints the generated signatures of HIP functions: tools/sig.py hipFoo hipBar ..."""
import re, sys, pathlib
src = (pathlib.Path(__file__).parent.parent / "crates/zlocm-hip-sys/src/hip.rs").read_text()
for n in sys.argv[1:]:
    m = re.search(r"pub fn %s\(([^)]*)\)\s*(?:->\s*([^;]+))?;" % n, src, re.S)
    args = re.sub(r"\s+", " ", m.group(1)).replace("::std::os::raw::", "").strip(" ,") if m else "MISSING"
    print(f"{n}({args}) -> {m.group(2) if m and m.group(2) else '()'}")
