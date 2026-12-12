#!/usr/bin/env bash
# Every library and program of IMAGE that loads a library zlocm replaces finds in zlocm's build every symbol it takes
# from the real one: the symbols it leaves undefined that the real library defines (and the C and C++ runtimes do
# not) are all in zlocm's export list. Programs built against a library's C++ internals (internal_consumers of
# tools/lib.sh) are left out.
# usage: tests/image/check_consumers.sh IMAGE
set -euo pipefail
source "$(dirname "$0")/../../tools/lib.sh"
image=${1:?usage: tests/image/check_consumers.sh IMAGE}
build_all
names=(libamdhip64.so libhipblas.so libhipblaslt.so librccl.so)
for line in "${math_libs[@]}"; do so=${line%% *}; names+=("${so%%.so*}.so"); done
# "LIBRARY-FILE CONSUMER SYMBOL" for each symbol a consumer takes from a replaced library.
needed=$(docker run --rm --entrypoint bash "$image" -c '
  find / -xdev -type f \( -name "*.so*" -o -perm -u+x \) 2>/dev/null | while read -r f; do
    readelf -d "$f" 2>/dev/null | sed -n "s/.*(NEEDED).*\[\(.*\)\]/\1/p" | sed "s|^|$f |"
  done > /tmp/needs
  # What the C and C++ runtimes define is taken from them, whoever else exports it too.
  for f in $(ldconfig -p | awk "/(libstdc\\+\\+|libgcc_s|libc|libm)\\.so\\.[0-9]+ \\(libc6,x86-64\\)/ {print \$NF}"); do
    nm -D --defined-only "$f" | awk "{print \$3}" | sed "s/@.*//"
  done | sort -u > /tmp/system
  for name in "$@"; do
    find / -xdev -name "$name*" -type f 2>/dev/null | while read -r lib; do
      nm -D --defined-only "$lib" | awk "{print \$3}" | sed "s/@.*//" | sort -u > /tmp/defined
      awk -v n="$name" "index(\$2, n) == 1 {print \$1}" /tmp/needs | sort -u | while read -r user; do
        [ "$user" = "$lib" ] && continue
        nm -D --undefined-only "$user" 2>/dev/null | awk "{print \$2}" | sed "s/@.*//" | sort -u |
          comm -12 - /tmp/defined | comm -23 - /tmp/system | sed "s|^|$lib $user |"
      done
    done
  done' check "${names[@]}")
fail=0
declare -A exported=()
while read -r lib user symbol; do
  # A replaced library's own needs are not the image's: zlocm's build is loaded in its place.
  [[ -n $(lib_kind "$user") && -n ${zlocm[$(lib_kind "$user")]:-} ]] && continue
  skip=
  for pattern in "${internal_consumers[@]}"; do [[ $user == $pattern ]] && skip=1; done
  [[ -n $skip ]] && continue
  kind=$(lib_kind "$lib")
  if [[ -z ${exported[$kind]:-} ]]; then
    exported[$kind]=$(nm -D --defined-only "${zlocm[$kind]}" | awk '$2 != "A" {print $3}' | sed 's/@.*//' | sort -u)
  fi
  grep -qxF "$symbol" <<< "${exported[$kind]}" || { echo "$user takes $symbol from $lib: not exported"; fail=1; }
done <<< "$needed"
[[ $fail == 0 ]] && echo "consumers ok: $(wc -l <<< "$needed") symbols taken from replaced libraries"
exit $fail
