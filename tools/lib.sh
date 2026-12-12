# Shared by the scripts of tools/ (and tests/image/check_exports.sh), which source it; bindgen.sh also sources it
# inside the ROCm image. Defines root, the repository's directory.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# find's tests for the libraries zlocm always replaces: ROCm's libamdhip64, libhipblas, libhipblaslt and librccl (the
# math libraries of math_libs are replaced when their NVIDIA libraries are found).
rocm_libs=(-name "libamdhip64.so*" -o -name "libhipblas.so*" -o -name "libhipblaslt.so*" -o -name "librccl.so*")

# Which of them the file PATH is: hip, hipblas, hipblaslt, rccl, or a math library's soname (math_libs).
lib_kind() {
  local l
  case $1 in
    */libamdhip64.so*) echo hip ;;
    */libhipblaslt.so*) echo hipblaslt ;;
    */librccl.so*) echo rccl ;;
    */libhipblas.so*) echo hipblas ;;
    *) for l in "${math_libs[@]}"; do
         l=${l%% *}; [[ ${1##*/} == "${l%%.so*}".so* ]] && { echo "$l"; return; }
       done ;;
  esac
}

# The host's NVIDIA library SONAME (libcudnn.so.9): its path, from the directories of ZLOCM_NVIDIA_LIBS (colon-
# separated) or the CUDA toolkit's (/usr/local/cuda/lib64); nothing when it is in none of them.
nvidia_path() {
  local dir dirs=${ZLOCM_NVIDIA_LIBS:-}
  for dir in ${dirs//:/ } /usr/local/cuda/lib64; do
    [[ -e $dir/$1 ]] && { readlink -f "$dir/$1"; return; }
  done
}

# The files to mount for the NVIDIA library SONAME, as "PATH NAME" lines: it, and the libraries of its directory it
# loads by the same stem and version (libcudnn.so.9: libcudnn_ops.so.9 and the others; libcublas.so.13:
# libcublasLt.so.13). Nothing when it is not found.
nvidia_files() {
  local path dir f dirs=${ZLOCM_NVIDIA_LIBS:-}
  path=$(nvidia_path "$1"); [[ -n $path ]] || return 0
  for dir in ${dirs//:/ } /usr/local/cuda/lib64; do [[ -e $dir/$1 ]] && break; done
  for f in "$dir/${1%%.so*}"*".so${1#*.so}"; do echo "$(readlink -f "$f") ${f##*/}"; done
}

# The math libraries zlocm replaces with NVIDIA's, one a line: the real library's soname, the crate built into it,
# and the sonames of the NVIDIA libraries it loads. Its exports are crates/CRATE/exports-NAME.txt (NAME: the soname
# up to ".so"), the real library's C functions (tools/bindgen.sh). tools/run.sh mounts zlocm's build over the real
# library only when it finds every NVIDIA library the line names (math_needs).
math_libs=(
  "libhipfft.so.0 zlocm-fft libcufft.so.12"
  "libhipfftw.so zlocm-fft libcufft.so.12"
  "librocfft.so.0 zlocm-fft libcufft.so.12"
  "libhiprand.so.1 zlocm-rand libcurand.so.10"
  "librocrand.so.1 zlocm-rand libcurand.so.10"
  "libhipsparse.so.4 zlocm-sparse libcusparse.so.12"
  "libhipsparselt.so.0 zlocm-sparselt libcusparseLt.so.0"
  "librocblas.so.5 zlocm-rocblas libcublas.so.13 libcublasLt.so.13"
  "libhipsolver.so.1 zlocm-solver libcusolver.so.12 libcublas.so.13 libcublasLt.so.13 libcusparse.so.12 libnvJitLink.so.13"
  "librocsolver.so.0 zlocm-rocsolver libcusolver.so.12 libcublas.so.13 libcublasLt.so.13 libcusparse.so.12 libnvJitLink.so.13"
  "librocsparse.so.1 zlocm-rocsparse libcusparse.so.12"
  "libMIOpen.so.1 zlocm-dnn libcudnn.so.9"
)

# Programs of the image that link a replaced library's C++ internals rather than its C API, which no replacement can
# provide: tests/image/check_consumers.sh leaves them out. MIOpenDriver is MIOpen's own benchmark driver, built
# against its descriptor and handle classes.
internal_consumers=(
  "*/bin/MIOpenDriver"
)

# The math_libs line of the soname SONAME, as its words (soname crate needs...).
math_line() { local l; for l in "${math_libs[@]}"; do [[ ${l%% *} == "$1" ]] && { echo "$l"; return; }; done; }

# Builds zlocm's libraries; zlocm[KIND] is the path of zlocm's build of each kind of lib_kind (a math library's kind
# is its soname).
build_all() {
  local hip blas rccl line
  hip=$("$root/tools/build-hip.sh")
  blas=$("$root/tools/build-blas.sh")
  rccl=$("$root/tools/build-rccl.sh")
  declare -gA zlocm=([hip]=$hip [hipblas]=${blas%$'\n'*} [hipblaslt]=${blas#*$'\n'} [rccl]=$rccl)
  while read -r line; do [[ -n $line ]] && zlocm[${line%% *}]=${line#* }; done < <("$root/tools/build-math.sh")
}

# The soname of the shared library LIB.
soname() { readelf -d "$1" | sed -n 's/.*soname: \[\(.*\)\]/\1/p'; }

# The symbols of LIB that make up its API, sorted, by the KIND of lib_kind: for hip, every exported symbol with its
# version ("name version"); for hipblas, its functions; for hipblaslt, the functions of hipBLASLt's own API (its C
# functions and hipblaslt_ext's C++ ones, not the standard library and rocRoller template instances it also
# exports); for rccl, its functions, not the C++ library's templates it also exports; for a math library, its C
# functions, not the C++ ones of its implementation, each with its version ("name version") when it has one.
symbols() {
  case $2 in
    hip) nm -D --defined-only --with-symbol-versions "$1" | awk '$2 != "A" {print $3}' | sed 's/@@*/ /' ;;
    hipblas) nm -D --defined-only "$1" | awk '$2 ~ /[TWi]/ {print $3}' ;;
    hipblaslt) nm -D --defined-only "$1" | awk '$2 ~ /[TWi]/ {print $3}' | grep -E '^hipblas|13hipblaslt_ext' ;;
    rccl) nm -D --defined-only "$1" | awk '$2 == "T" {print $3}' ;;
    *) nm -D --defined-only --with-symbol-versions "$1" | awk '$2 ~ /[TWi]/ {print $3}' | grep -v '^_Z' |
         sed 's/@@*/ /' ;;
  esac | LC_ALL=C sort -u
}

# Builds CRATE's static library, release or with --debug (FLAG) debug: sets profile (the target directory's) and
# out (target/zlocm, made).
build_crate() { # CRATE [FLAG]
  local flag=--release
  profile=release
  [[ ${2:-} == --debug ]] && { profile=debug; flag=; }
  cargo build $flag -q -p "$1" --manifest-path "$root/Cargo.toml"
  out=$root/target/zlocm
  mkdir -p "$out"
}

# A linker version script exporting the symbols of the list LIST (one a line, # comments) and hiding the rest. A
# line "name version" puts the symbol in that version: one node per version, in order of first appearance, each
# inheriting the previous (MIOpen's functions are all MIOPEN_HIP_1).
version_script() { # LIST
  if grep -v '^#' "$1" | grep -q ' '; then
    grep -v '^#' "$1" | awk '{ if (!($2 in seen)) { seen[$2] = 1; order[++n] = $2 } syms[$2] = syms[$2] "    " $1 ";\n" }
      END { for (i = 1; i <= n; i++) {
              v = order[i]; printf "%s {\n  global:\n%s", v, syms[v]
              if (i == 1) printf "  local: *;\n};\n"; else printf "} %s;\n", order[i-1] } }'
    return
  fi
  echo "{"
  echo "  global:"
  grep -v '^#' "$1" | sed 's/.*/    &;/'
  echo "  local: *;"
  echo "};"
}
