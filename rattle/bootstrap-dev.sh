#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# A trusted, compatible seed builds the current compiler once, for local experiments only.
# The default output is build/rattle-dev and the five bootstrap stages are never touched.
set -euo pipefail
shopt -s inherit_errexit

script_dir=$(cd "$(dirname "$0")" && pwd)
caller_dir=$(pwd -P)
resolve_existing() {
  case $1 in /*) realpath -- "$1" ;; *) realpath -- "$caller_dir/$1" ;; esac
}
resolve_output() {
  local path=$1
  case $path in /*) ;; *) path=$caller_dir/$path ;; esac
  mkdir -p "$(dirname "$path")"
  printf '%s/%s\n' "$(cd "$(dirname "$path")" && pwd)" "$(basename "$path")"
}
case $# in
  0) output=$script_dir/build/rattle-dev; seed=$script_dir/build/rattle ;;
  1) output=$script_dir/build/rattle-dev; seed=$(resolve_existing "$1") ;;
  2) output=$(resolve_output "$1"); seed=$(resolve_existing "$2") ;;
  *) echo "usage: $0 [SEED | OUTPUT SEED]" >&2; exit 2 ;;
esac
[ -f "$seed" ] && [ -x "$seed" ] || { echo "error: no executable seed at $seed" >&2; exit 1; }
cd "$script_dir"
[ ! "$seed" -ef "$PWD/build/rattle-dev" ] || { echo "error: use a seed other than build/rattle-dev" >&2; exit 1; }
source bootstrap/steps.sh
mkdir -p build
exec 9>build/quest-logic-hashes.lock
flock -n 9 || { echo "error: another build is generating sources" >&2; exit 1; }
work=$(mktemp -d build/dev.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
export ANTT_CACHE_DIR=$PWD/$work/antt-cache
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-1}
fast=(--config profile.release.lto=false --config profile.release.codegen-units=16)

echo 'Generating sources'
build_antt "${fast[@]}"
generate_sources
bootstrap/mounts/generate.sh

# One compiler invocation at a time, regardless of the machine's core count. Reuse only
# complete outputs of the same seed, scripts, crate sources and transitive dependencies.
common=$(sha256sum "$seed" bootstrap-dev.sh bootstrap/steps.sh bootstrap/mounts/generate.sh)
generated=$(find build/compiler build/mounts build/x86-model build/call-table -type f -print0 2>/dev/null |
  sort -z | xargs -0 -r sha256sum)
cache=build/dev-cache
mkdir -p "$cache"
declare -A keys
labels=$(crates compiler/cli/rattle)
for crate in $labels; do
  id=$(name "$crate")
  src=$(root "$crate")
  [ -f "$src" ] || { echo "error: missing or ambiguous root for $crate" >&2; exit 1; }
  deps=$(dependencies "$crate")
  key=$({
    printf '%s\n' "$common" "$generated" "$crate" "$src"
    for dep in $deps; do echo "$dep ${keys[$dep]}"; done
    find -L "${src%/*}" -type f -print0 | sort -z | xargs -0 -r sha256sum
  } | sha256sum)
  keys[$crate]=$key
  files=("$id".{interface,codegen-interface,object})
  if [ -f "$cache/$id.inputs" ] && [ "$(cat "$cache/$id.inputs")" = "$key" ]; then
    (cd "$cache" && require_plain_files "${files[@]}" "$id.outputs" && sha256sum "${files[@]}") | cmp - "$cache/$id.outputs"
    cp "${files[@]/#/$cache/}" "$work/"
  else
    echo "  Compiling $id"
    source_step "$seed" "$work" "$crate" interface
    source_step "$seed" "$work" "$crate" codegen-interface
    source_step "$seed" "$work" "$crate" object
    (cd "$work" && require_plain_files "${files[@]}" &&
      sha256sum "${files[@]}" > "$id.outputs" && echo "$key" > "$id.inputs")
  fi
done
source_step "$seed" "$work" compiler/antt shims
step "$seed" "$work" rattle imports "$work"/*.object

echo 'Building the unprofiled AnTT image'
workspace=build/cargo/dev-image
lay_out_image
require_plain_files "$work"/{antt.shims,rattle.imports}
cp "$work"/{antt.shims,rattle.imports} "$workspace/"
cargo_in_workspace "$workspace" build/cargo/dev CARGO_BUILD_JOBS="$CARGO_BUILD_JOBS" -- \
  "${fast[@]}" --config profile.release.incremental=true --offline --bin image -- -Lnative=. -Clink-arg=--build-id=sha1
link "$seed" "$work" rattle --image "build/cargo/dev/$musl/release/image"
stamp=$(antt --version | sed -n 's/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p')
[ -n "$stamp" ] && grep -aFq "$stamp" "$work/rattle" || { echo 'error: wrong AnTT source stamp' >&2; exit 1; }

# Invalidate first so that a crash while replacing a crate cannot leave a usable entry.
for inputs in "$work"/*.inputs; do
  [ -f "$inputs" ] || continue
  id=${inputs##*/}
  id=${id%.inputs}
  rm -f "$cache/$id.inputs"
  mv "$work/$id".{interface,codegen-interface,object,outputs} "$cache/"
  mv "$inputs" "$cache/"
done
mkdir -p "$(dirname "$output")"
mv -T "$work/rattle" "$output"
echo "Built $output (unproved). Use bootstrap.sh for landing."
