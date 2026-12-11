#!/usr/bin/env bash
# Regenerates crates/zlocm-isa/src/tables/<arch>.rs, the opcode tables, from an image's llvm-mc.
# Usage: tools/gen-isa.sh [IMAGE]
set -euo pipefail
image=${1:-${ZLOCM_IMAGE:?give a ROCm image as the argument or in ZLOCM_IMAGE}}
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$root/crates/zlocm-isa/src/tables"
for arch in gfx950 gfx1250; do
  docker run --rm --entrypoint python3 -v "$root/tools:/tools:ro" "$image" /tools/gen-isa.py "$arch" \
    > "$root/crates/zlocm-isa/src/tables/$arch.rs"
  echo "$arch: $(grep -o '"[a-z][a-z0-9_]*"' "$root/crates/zlocm-isa/src/tables/$arch.rs" | wc -l) opcodes"
done
