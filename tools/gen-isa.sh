#!/usr/bin/env bash
# Regenerates crates/zlocm-isa/src/tables/<arch>.rs, the opcode tables, tests/data/<arch>/opcodes.txt, one
# instruction of each opcode, and tests/data/<arch>/forms.txt, every form of them (modifiers, operand kinds, SDWA and
# DPP), from an image's llvm-mc; the translation tests translate both lists. A file is replaced only
# once its generation succeeded.
# Usage: tools/gen-isa.sh [IMAGE]
set -euo pipefail
image=${1:-${ZLOCM_IMAGE:?give a ROCm image as the argument or in ZLOCM_IMAGE}}
root=$(cd "$(dirname "$0")/.." && pwd)
tables=$root/crates/zlocm-isa/src/tables
mkdir -p "$tables"
tmp=$(mktemp "$tables/.gen-isa.XXXXXX")
trap 'rm -f -- "$tmp"' EXIT
for arch in gfx950 gfx1250; do
  docker run --rm --entrypoint python3 -v "$root/tools:/tools:ro" "$image" /tools/gen-isa.py "$arch" > "$tmp"
  chmod 644 "$tmp"
  mv -- "$tmp" "$tables/$arch.rs"
  docker run --rm --entrypoint python3 -v "$root/tools:/tools:ro" "$image" /tools/gen-isa.py "$arch" --encodings > "$tmp"
  chmod 644 "$tmp"
  mv -- "$tmp" "$root/tests/data/$arch/opcodes.txt"
  docker run --rm --entrypoint python3 -v "$root/tools:/tools:ro" "$image" /tools/gen-isa.py "$arch" --variants > "$tmp"
  chmod 644 "$tmp"
  mv -- "$tmp" "$root/tests/data/$arch/forms.txt"
  echo "$arch: $(grep -o '"[a-z][a-z0-9_]*"' "$tables/$arch.rs" | wc -l) opcodes"
done
