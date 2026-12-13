"""Runs amd-smi or rocm-smi (the first argument) as installed, with amdgpu's module state answered "live": both
tools read /sys/module/amdgpu before they initialize their library, and a host whose GPUs are NVIDIA's has no
amdgpu module."""
import builtins
import io
import os.path
import pathlib
import runpy
import sys

MODULE = "/sys/module/amdgpu"
INITSTATE = MODULE + "/initstate"
exists, path_exists, read_text = os.path.exists, pathlib.Path.exists, pathlib.Path.read_text
os.path.exists = lambda p: str(p) in (MODULE, INITSTATE) or exists(p)
pathlib.Path.exists = lambda p, *a, **k: str(p) in (MODULE, INITSTATE) or path_exists(p, *a, **k)
pathlib.Path.read_text = lambda p, *a, **k: "live\n" if str(p) == INITSTATE else read_text(p, *a, **k)
real_open = builtins.open
builtins.open = lambda f, *a, **k: io.StringIO("live\n") if str(f) == INITSTATE else real_open(f, *a, **k)
tool = sys.argv[1]
script = {"amd-smi": "/opt/rocm/bin/amd-smi", "rocm-smi": "/opt/rocm/libexec/rocm_smi/rocm_smi.py"}[tool]
sys.path.insert(0, os.path.dirname(script))
sys.argv = ["/opt/rocm/bin/" + tool] + sys.argv[2:]
runpy.run_path(script, run_name="__main__")
