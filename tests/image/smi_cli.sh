#!/bin/bash
# The amd-smi and rocm-smi command-line tools on zlocm's libamd_smi and librocm_smi64. Both read amdgpu's module
# state from /sys before they initialize their library; smi_cli.py runs them with that check answered as on a host
# with amdgpu loaded, and is otherwise the tools as installed.
set -euo pipefail
cd /tmp
cli=/zlocm/tests/image/smi_cli.py
check() { # NAME PATTERN OUTPUT
  grep -Eq "$2" <<<"$3" || { echo "$1: no match for '$2' in:"; echo "$3"; exit 1; }
}
out=$(python3 $cli amd-smi list); check "amd-smi list" 'BDF: [0-9a-f]{4}:[0-9a-f]{2}:[0-9a-f]{2}\.0' "$out"
out=$(python3 $cli amd-smi static); echo "$out" | head -30
check "amd-smi static" 'TARGET_GRAPHICS_VERSION: gfx[0-9a-f]+' "$out"
check "amd-smi static" 'SIZE: [1-9][0-9]* MB' "$out"
out=$(python3 $cli amd-smi metric); echo "$out" | grep -E 'GFX_ACTIVITY|SOCKET_POWER|HOTSPOT|USED_VRAM'
check "amd-smi metric" 'SOCKET_POWER: [1-9][0-9]* W' "$out"
check "amd-smi metric" 'HOTSPOT: [1-9][0-9]* °C' "$out"
check "amd-smi metric" 'USED_VRAM: [1-9][0-9]* MB' "$out"
out=$(python3 $cli amd-smi monitor); echo "$out"; check "amd-smi monitor" ' [0-9]+ W +[0-9]+ °C' "$out"
out=$(python3 $cli amd-smi version); check "amd-smi version" 'AMDSMI Library version: 26\.2\.2' "$out"
out=$(python3 $cli rocm-smi); echo "$out"; check "rocm-smi" '[0-9.]+°C +[0-9.]+W' "$out"
out=$(python3 $cli rocm-smi --showmeminfo vram --showproductname --showbus)
check "rocm-smi --showmeminfo" 'VRAM Total Memory \(B\): [1-9][0-9]*' "$out"
check "rocm-smi --showproductname" 'GFX Version:[[:space:]]+gfx[0-9a-f]+' "$out"
check "rocm-smi --showbus" 'PCI Bus: [0-9A-Fa-f]{4}:' "$out"
python3 /zlocm/tests/image/smi_cli_compare.py
echo ok
