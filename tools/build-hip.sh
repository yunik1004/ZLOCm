#!/usr/bin/env bash
# Builds target/zlocm/libamdhip64.so.7: the zlocm-hip static library linked with the real libamdhip64's soname and
# symbol versions (zlocm-hip-sys/exports.txt), so binaries linked against ROCm resolve every versioned symbol.
# __gnu_*_ieee are left out (see zlocm-hip/src/extra.rs).
# usage: tools/build-hip.sh [--debug]
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
profile=release; flag=--release
[[ ${1:-} == --debug ]] && { profile=debug; flag=; }
cargo build $flag -q -p zlocm-hip --manifest-path "$root/Cargo.toml"
out=$root/target/zlocm; mkdir -p "$out"
# One version node per version, in the real library's order, each inheriting the previous; local: * hides the rest.
awk '!/^#/ { if (!($2 in seen)) { seen[$2] = 1; order[++n] = $2 } syms[$2] = syms[$2] "    " $1 ";\n" }
  END { for (i = 1; i <= n; i++) {
          v = order[i]; printf "%s {\n  global:\n%s", v, syms[v]
          if (i == 1) printf "  local: *;\n};\n"; else printf "} %s;\n", order[i-1] } }' \
  <(grep -v -e '^#' -e '^__gnu_' "$root/crates/zlocm-hip-sys/exports.txt" | sort -t' ' -k2,2V -k1,1) > "$out/libamdhip64.map"
cc -shared -o "$out/libamdhip64.so.7" -Wl,-soname,libamdhip64.so.7 -Wl,--version-script="$out/libamdhip64.map" \
  -Wl,--whole-archive "$root/target/$profile/libamdhip64.a" -Wl,--no-whole-archive -lpthread -ldl -lm -lgcc_s -lc
echo "$out/libamdhip64.so.7"
