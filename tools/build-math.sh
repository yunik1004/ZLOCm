#!/usr/bin/env bash
# Builds zlocm's math libraries (math_libs of tools/lib.sh) into target/zlocm: each from its crate's static library,
# with the real library's soname, exporting exactly crates/CRATE/exports-NAME.txt, with the symbol versions the list
# gives (MIOpen's MIOPEN_HIP_1). Prints "SONAME PATH" for each.
# usage: tools/build-math.sh [--debug]
set -euo pipefail
source "$(dirname "$0")/lib.sh"
declare -A built=()
for line in "${math_libs[@]}"; do
  read -r so crate _ <<< "$line"
  [[ -n ${built[$crate]:-} ]] || { build_crate "$crate" "${1:-}"; built[$crate]=1; }
  name=${so%%.so*}
  version_script "$root/crates/$crate/exports-${name#lib}.txt" > "$out/$name.map"
  cc -shared -o "$out/$so" -Wl,-soname,"$so" -Wl,--version-script="$out/$name.map" \
    -Wl,--whole-archive "$root/target/$profile/lib${crate//-/_}.a" -Wl,--no-whole-archive -lpthread -ldl -lm -lgcc_s -lc
  echo "$so $out/$so"
done
