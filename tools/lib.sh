# Shared by the scripts of tools/ (and tests/image/check_exports.sh), which source it; bindgen.sh also sources it
# inside the ROCm image. Defines root, the repository's directory.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# find's tests for the libraries zlocm replaces: ROCm's libamdhip64, libhipblas, libhipblaslt and librccl.
rocm_libs=(-name "libamdhip64.so*" -o -name "libhipblas.so*" -o -name "libhipblaslt.so*" -o -name "librccl.so*")

# Which of them the file PATH is: hip, hipblas, hipblaslt or rccl.
lib_kind() {
  case $1 in
    */libamdhip64.so*) echo hip ;;
    */libhipblaslt.so*) echo hipblaslt ;;
    */librccl.so*) echo rccl ;;
    *) echo hipblas ;;
  esac
}

# Builds zlocm's libraries; zlocm[KIND] is the path of zlocm's build of each kind of lib_kind.
build_all() {
  local hip blas rccl
  hip=$("$root/tools/build-hip.sh")
  blas=$("$root/tools/build-blas.sh")
  rccl=$("$root/tools/build-rccl.sh")
  declare -gA zlocm=([hip]=$hip [hipblas]=${blas%$'\n'*} [hipblaslt]=${blas#*$'\n'} [rccl]=$rccl)
}

# The soname of the shared library LIB.
soname() { readelf -d "$1" | sed -n 's/.*soname: \[\(.*\)\]/\1/p'; }

# The symbols of LIB that make up its API, sorted, by the KIND of lib_kind: for hip, every exported symbol with its
# version ("name version"); for hipblas, its functions; for hipblaslt, the functions of hipBLASLt's own API (its C
# functions and hipblaslt_ext's C++ ones, not the standard library and rocRoller template instances it also
# exports); for rccl, its functions, not the C++ library's templates it also exports.
symbols() {
  case $2 in
    hip) nm -D --defined-only --with-symbol-versions "$1" | awk '$2 != "A" {print $3}' | sed 's/@@*/ /' ;;
    hipblas) nm -D --defined-only "$1" | awk '$2 ~ /[TWi]/ {print $3}' ;;
    hipblaslt) nm -D --defined-only "$1" | awk '$2 ~ /[TWi]/ {print $3}' | grep -E '^hipblas|13hipblaslt_ext' ;;
    rccl) nm -D --defined-only "$1" | awk '$2 == "T" {print $3}' ;;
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

# A linker version script exporting the symbols of the list LIST (one a line, # comments) and hiding the rest.
version_script() { # LIST
  echo "{"
  echo "  global:"
  grep -v '^#' "$1" | sed 's/.*/    &;/'
  echo "  local: *;"
  echo "};"
}
