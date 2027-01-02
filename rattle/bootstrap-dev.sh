#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# A trusted, compatible seed builds the current compiler once (1 stage), for fast PR/queue/dev
# iteration. Output is always build/rattle-dev; the five bootstrap stages and build/rattle are
# never touched.
#
# Both the helper `antt-dev` CLI and the static `image` build inside one shared incremental Cargo
# workspace (build/cargo/dev-image + build/cargo/dev), so `antt-elab` compiles once instead of twice.
#
# --optimize compiles the crates as stage 4 does, at O3 with the checked-in profile. That takes longer to build and
# proves several times faster, so the merge queue uses it. With --reuse-image-cache, it links the profiled image that
# a nightly bootstrap put into RATTLE_COMPILER_CACHE, if one was made of the same sources.
set -euo pipefail
shopt -s inherit_errexit

script_dir=$(cd "$(dirname "$0")" && pwd)
caller_dir=$(pwd -P)
resolve_existing() {
  case $1 in /*) realpath -- "$1" ;; *) realpath -- "$caller_dir/$1" ;; esac
}

cd "$script_dir"
source bootstrap/steps.sh

usage() { echo "usage: $0 [--optimize [--reuse-image-cache]] [SEED]" >&2; exit 2; }
mode=baseline reuse_image_cache=0
while :; do
  case "${1:-}" in
    --optimize) mode=optimize ;;
    --reuse-image-cache) reuse_image_cache=1 ;;
    -*) usage ;;
    *) break ;;
  esac
  shift
done
if [ "$reuse_image_cache" = 1 ]; then
  [ "$mode" = optimize ] || usage
  [ -n "${RATTLE_COMPILER_CACHE:-}" ] || { echo "error: --reuse-image-cache needs RATTLE_COMPILER_CACHE" >&2; exit 2; }
fi

case $# in
  0)
    if [ -f "$script_dir/build/rattle" ] && [ -x "$script_dir/build/rattle" ]; then
      seed=$script_dir/build/rattle
    elif [ -n "${RATTLE_COMPILER_CACHE:-}" ] && seed=$(find_verified_seed_in_cache "$(realpath -m "$RATTLE_COMPILER_CACHE")"); then
      echo "Using verified seed from RATTLE_COMPILER_CACHE: $seed"
    else
      echo "error: no executable seed at $script_dir/build/rattle and no verified seed in RATTLE_COMPILER_CACHE" >&2
      exit 1
    fi
    ;;
  1) seed=$(resolve_existing "$1") ;;
  *) usage ;;
esac
[ -f "$seed" ] && [ -x "$seed" ] || { echo "error: no executable seed at $seed" >&2; exit 1; }
[ ! "$seed" -ef "$PWD/build/rattle-dev" ] || { echo "error: use a seed other than build/rattle-dev" >&2; exit 1; }

mkdir -p build
exec 9>build/quest-logic-hashes.lock
flock 9
work=$(mktemp -d build/dev.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
export ANTT_CACHE_DIR=$PWD/$work/antt-cache
export CARGO_BUILD_JOBS
CARGO_BUILD_JOBS=$(../scripts/build-jobs.sh 6)
if [ $mode = optimize ]; then
  # 32 of these took 1.5 GiB together (docs/bootstrap-spike.md).
  crate_jobs=${RATTLE_DEV_JOBS:-$(CARGO_BUILD_JOBS= ../scripts/build-jobs.sh 1 32)}
else
  crate_jobs=${RATTLE_DEV_JOBS:-$(CARGO_BUILD_JOBS= ../scripts/build-jobs.sh 3 8)}
fi
fast=(--config profile.release.lto=false --config profile.release.codegen-units=16 --config profile.release.incremental=true)

dev_image_hash_at_start=$(hash_dev_image $mode)
dev_workspace=build/cargo/dev-image
dev_target=${RATTLE_DEV_CARGO_TARGET_DIR:-$PWD/build/cargo/dev}
dev_target=$(realpath -m "$dev_target")
mkdir -p "$dev_target"

build_antt_dev
lay_out_dev_workspace "$dev_workspace"

echo 'Generating sources'
generate_sources
bootstrap/mounts/generate.sh

stamp=$(build/cargo/release/antt --version |
  sed -n 's/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p')
[ -n "$stamp" ] || { echo "error: can't read AnTT's source stamp" >&2; exit 1; }
tmp_stamp=$(mktemp "$work/stamp.XXXXXX")
printf '%s\n' "pub const SOURCE: &[u8] = b\"$stamp\";" > "$tmp_stamp"
sync_file "$tmp_stamp" "$dev_workspace/antt_source_stamp.rs" 644

# Content-addressed crate cache (shared across worktrees when RATTLE_DEV_CACHE is set).
# Hash seed content without its absolute path so separate worktrees share crate hits.
seed_sha=$(sha256sum < "$seed" | cut -d' ' -f1)
common=$(printf 'seed=%s\n' "$seed_sha"; sha256sum bootstrap-dev.sh bootstrap/{crates,steps}.sh bootstrap/mounts/generate.sh)
cache_root=${RATTLE_DEV_CACHE:-$PWD/build/dev-cache}
cache_root=$(realpath -m "$cache_root")
mkdir -p "$cache_root" 2>/dev/null || true
cache_writable=0
[ -d "$cache_root" ] && [ -w "$cache_root" ] && cache_writable=1

declare -A keys
crate_key() {
  local c=$1 s=$2 d=$3 dep
  {
    printf '%s\n' "$common" "$c" "$s"
    for dep in $d; do echo "$dep ${keys[$dep]}"; done
    find -L "${s%/*}" -type f -print0 | sort -z | xargs -0 -r sha256sum
  } | sha256sum | cut -d' ' -f1
}

verify_dev_entry() {
  local entry=$1 id=$2
  [ -d "$entry" ] && [ ! -L "$entry" ] || return 1
  local files=("$id".{interface,codegen-interface,object})
  (cd "$entry" && require_plain_files "${files[@]}" outputs.sha256 && sha256sum "${files[@]}" | cmp -s - outputs.sha256)
}

store_dev_entry() {
  local id=$1 key=$2
  [ "$cache_writable" -eq 1 ] || return 0
  local dir="$cache_root/$id" entry="$cache_root/$id/$key" tmp
  if verify_dev_entry "$entry" "$id" 2>/dev/null; then
    return 0
  fi
  [ -e "$entry" ] && rm -rf "$entry" 2>/dev/null || true
  mkdir -p "$dir"
  tmp=$(mktemp -d "$dir/.entry.XXXXXX")
  local files=("$id".{interface,codegen-interface,object})
  for f in "${files[@]}"; do
    cp "$work/$f" "$tmp/$f"
  done
  (cd "$tmp" && sha256sum "${files[@]}" > outputs.sha256)
  mv --no-clobber --no-target-directory "$tmp" "$entry" 2>/dev/null || verify_dev_entry "$entry" "$id" 2>/dev/null || true
  rm -rf "$tmp"
}

# Compiles each crate without optimization, or takes it from the crate cache.
compile_baseline() {
  unproved_options "$seed"
  labels=$(crates compiler/cli/rattle)
  hits=0
  misses=0
  obj_pids=()
  obj_failed=0

  wait_one_obj() {
    local pid=${obj_pids[0]}
    obj_pids=("${obj_pids[@]:1}")
    wait "$pid" || obj_failed=1
  }

  for crate in $labels; do
    id=$(name "$crate")
    src=$(root "$crate")
    [ -f "$src" ] || { echo "error: missing or ambiguous root for $crate" >&2; exit 1; }
    deps=$(dependencies "$crate")
    key=$(crate_key "$crate" "$src" "$deps")
    keys[$crate]=$key
    entry="$cache_root/$id/$key"
    if verify_dev_entry "$entry" "$id"; then
      cp "$entry/$id".{interface,codegen-interface,object} "$work/"
      hits=$((hits + 1))
    else
      echo "  Compiling $id"
      misses=$((misses + 1))
      source_step "$seed" "$work" "$crate" interface
      source_step "$seed" "$work" "$crate" codegen-interface
      # Compile the crate object in a bounded worker pool while dependents advance on its interfaces.
      while [ "${#obj_pids[@]}" -ge "$crate_jobs" ]; do
        wait_one_obj
      done
      (
        source_step "$seed" "$work" "$crate" object
        # An edit during compilation would file outputs under the old sources' key.
        after_key=$(crate_key "$crate" "$src" "$deps")
        [ "$after_key" = "$key" ] || { echo "error: $crate changed while it was compiled" >&2; exit 1; }
        (cd "$work" && require_plain_files "$id".{interface,codegen-interface,object})
        store_dev_entry "$id" "$key"
      ) &
      obj_pids+=($!)
    fi
  done

  for pid in "${obj_pids[@]}"; do
    wait "$pid" || obj_failed=1
  done
  [ "$obj_failed" -eq 0 ] || { echo "error: one or more crate object compilations failed" >&2; exit 1; }
  echo "Crate compilation complete ($hits cache hits, $misses compiled, jobs=$crate_jobs)"
}

if [ $mode = optimize ]; then
  sources_at_start=$(hash_compiler)
  echo "Compiling at O3 (jobs=$crate_jobs)"
  CRATE_JOBS=$crate_jobs optimize "$seed" "$work" -O3 --profile compiler/cli/rattle/profile.txt
  [ "$(hash_compiler)" = "$sources_at_start" ] || { echo "error: a source changed while it was compiled" >&2; exit 1; }
else
  compile_baseline
fi

source_step "$seed" "$work" compiler/antt shims
step "$seed" "$work" rattle imports "$work"/*.object

require_plain_files "$work"/{antt.shims,rattle.imports}
image_key=$(hash_pgo_image_inputs "$work"/{antt.shims,rattle.imports} "$stamp")
if [ "$reuse_image_cache" = 1 ] &&
   take_cached_image "$(realpath -m "$RATTLE_COMPILER_CACHE")" "$image_key" "$stamp" "$PWD/$work/image"; then
  echo "Reusing the verified image $image_key"
  linked_image=$PWD/$work/image
else
  echo "Linking unprofiled AnTT image (reusing $dev_target)"
  imports_changed=0
  if [ ! -f "$dev_workspace/rattle.imports" ] || ! cmp -s "$work/rattle.imports" "$dev_workspace/rattle.imports"; then
    imports_changed=1
  fi
  sync_file "$work/antt.shims" "$dev_workspace/antt.shims" 644
  sync_file "$work/rattle.imports" "$dev_workspace/rattle.imports" 644
  # Cargo does not track native #[link] objects; force relink when rattle.imports changes.
  [ "$imports_changed" -eq 0 ] || touch "$dev_workspace/main.rs"
  fetch_antt_crates
  cargo_in_workspace "$dev_workspace" "$dev_target" CARGO_BUILD_JOBS="$CARGO_BUILD_JOBS" -- \
    "${fast[@]}" --offline --bin image -- -Lnative=. -Clink-arg=--build-id=sha1
  linked_image=$dev_target/$musl/release/image
fi
link "$seed" "$work" rattle --image "$linked_image"
grep -aFq "$stamp" "$work/rattle" || { echo 'error: wrong AnTT source stamp' >&2; exit 1; }

dev_image_hash_at_end=$(hash_dev_image $mode)
rm -f build/rattle-dev.image-hash
mv -T "$work/rattle" build/rattle-dev
if [ "$dev_image_hash_at_end" = "$dev_image_hash_at_start" ]; then
  printf '%s\n' "$dev_image_hash_at_end" > "$work/rattle-dev.image-hash"
  mv -T "$work/rattle-dev.image-hash" build/rattle-dev.image-hash
else
  echo "warning: dev image inputs changed during build; not recording build/rattle-dev.image-hash" >&2
fi
echo "Built build/rattle-dev (1-stage dev compiler, $mode)."
echo 'Nightly and bootstrap PRs verify 5-stage stage4==stage5.'
