#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Builds the compiler, as build/rattle.
#
#   Stage 0 is antt, which Cargo builds.
#   Stage 1 is a slow compiler with no prover, which antt builds with the reference and a proved backend.
#   Stage 2 is the whole compiler, which stage 1 builds.
#   Stage 3 is a dev build of the same, which stage 2 builds. It is fast enough to run O3.
#   Stage 4 is the same at O3, which stage 3 builds. A checked-in profile guides it; nothing is measured.
#   Stage 5 is that again, which stage 4 builds. The two have to be equal, byte for byte.
#
# For local iteration, --dev [SEED] writes build/rattle-dev. See docs/bootstrap-spike.md.
# For explicit seedless reuse of an already-verified cache entry, --from-cache installs build/rattle
# from RATTLE_COMPILER_CACHE without running any bootstrap stage (never verifies a seed migration or
# stage 4/5 equivalence).
#
# Given a compiler, as in `./bootstrap.sh build/rattle`, it has that build stage 1, which is much faster.
# That compiler is then trusted, and no stage has a theorem.

set -euo pipefail
shopt -s inherit_errexit

if [ "${1:-}" = --dev ]; then
  shift
  exec "$(dirname "$0")/bootstrap-dev.sh" "$@"
fi

from_cache=0
from_cache_exact=0
if [ "${1:-}" = --from-cache ]; then
  shift
  if [ "${1:-}" = --exact ]; then
    shift
    from_cache_exact=1
  fi
  if [ $# -gt 0 ]; then
    echo "error: --from-cache takes no seed argument (usage: $0 --from-cache [--exact])" >&2
    exit 2
  fi
  from_cache=1
fi

# Only the merge queue's gate passes this. Every other bootstrap builds AnTT's image from source.
REUSE_IMAGE_CACHE=0
if [ "${1:-}" = --reuse-image-cache ]; then
  shift
  [ -n "${1:-}" ] || { echo "error: --reuse-image-cache needs a seed (usage: $0 --reuse-image-cache SEED)" >&2; exit 2; }
  [ -n "${RATTLE_COMPILER_CACHE:-}" ] || { echo "error: --reuse-image-cache needs RATTLE_COMPILER_CACHE" >&2; exit 2; }
  REUSE_IMAGE_CACHE=1
fi
case "${1:-}" in -*) echo "error: unknown option $1" >&2; exit 2 ;; esac
[ $# -le 1 ] || { echo "error: only one seed can be given" >&2; exit 2; }

given=${1:+$(realpath "$1")}
cd "$(dirname "$0")"
source bootstrap/steps.sh

compute_cache_keys() {
  local expected_antt expected_compiler expected_compiler_only expected_logic_sha256 expected_image_sha256
  expected_antt=$(build/cargo/release/antt --version | sed -n 's/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p')
  [ -n "$expected_antt" ] || { echo "error: missing AnTT source hash" >&2; exit 1; }
  compiler_version > build/cache-version
  expected_compiler=$(cut -d' ' -f1 build/cache-version)
  expected_compiler_only=$(hash_compiler_only)
  hash_logic > build/cache-logic-hashes
  LC_ALL=C sort -u build/cache-logic-hashes -o build/cache-logic-hashes
  expected_logic_sha256=$(sha256sum build/cache-logic-hashes | cut -d' ' -f1)
  expected_image_sha256=$(hash_image)
  CACHE_EXPECTED_ANTT=$expected_antt
  CACHE_EXPECTED_IMAGE=$expected_image_sha256
  CACHE_FULL_KEY="$expected_antt-$expected_compiler-$expected_logic_sha256-$expected_image_sha256"
  CACHE_COMPILER_ONLY_KEY="$expected_antt-$expected_compiler_only-$expected_logic_sha256-$expected_image_sha256"
}

if [ "$from_cache" -eq 1 ]; then
  if [ -z "${RATTLE_COMPILER_CACHE:-}" ]; then
    echo "error: --from-cache requires RATTLE_COMPILER_CACHE to be set" >&2
    exit 1
  fi
  mkdir -p build
  export CARGO_BUILD_JOBS
  CARGO_BUILD_JOBS=$(../scripts/build-jobs.sh 6)
  build_antt_dev
  generate_sources
  compute_cache_keys
  cache_root=$(realpath -m "$RATTLE_COMPILER_CACHE")
  cache_entry="$cache_root/$CACHE_FULL_KEY"
  compiler_only_entry="$cache_root/by-compiler/$CACHE_COMPILER_ONLY_KEY"
  if verify_cached_rattle "$cache_entry"; then
    rm -f build/rattle.image-hash
    install_atomic "$cache_entry/rattle" build/rattle
    check_rattle_stamps "$PWD/build/rattle" "$CACHE_EXPECTED_ANTT" build/cache-version
    printf '%s\n' "$CACHE_EXPECTED_IMAGE" > build/.image-hash.tmp && mv -T build/.image-hash.tmp build/rattle.image-hash
    echo "Installed build/rattle from RATTLE_COMPILER_CACHE (exact key; no bootstrap stage ran; does not verify seed migration or stage 4/5 equivalence)."
  elif [ "$from_cache_exact" -eq 0 ] && verify_cached_rattle "$compiler_only_entry"; then
    rm -f build/rattle.image-hash
    install_atomic "$compiler_only_entry/rattle" build/rattle
    check_rattle_stamps "$PWD/build/rattle" "$CACHE_EXPECTED_ANTT" build/cache-version library-only
    printf '%s\n' "$CACHE_EXPECTED_IMAGE" > build/.image-hash.tmp && mv -T build/.image-hash.tmp build/rattle.image-hash
    echo "Installed build/rattle from RATTLE_COMPILER_CACHE/by-compiler (library-only delta; no bootstrap stage ran; does not verify seed migration or stage 4/5 equivalence)."
    echo "Its own hash is that of another library, so direct bazel commands need --//bazel:allow_stale_rattle=true."
  else
    echo "error: no verified cached compiler at $cache_entry" >&2
    [ "$from_cache_exact" -eq 0 ] && echo "  (and no compiler-only match at $compiler_only_entry)" >&2
    echo "run ./bootstrap.sh with a trusted seed compiler to build and publish one" >&2
    exit 1
  fi
  sha256sum build/rattle
  exit 0
fi

rm -rf build/stage{1..5}
mkdir -p build/stage{1..5}

# antt trusts its cache, and two builds that share one overwrite each other's modules.
export ANTT_CACHE_DIR=$PWD/build/stage1/antt-cache

echo "Stage 0"
# With a compiler given, antt has little to do, so it isn't worth optimizing fully.
CARGO_BUILD_JOBS=$(../scripts/build-jobs.sh 6) build_antt ${given:+--config profile.release.lto=false --config profile.release.codegen-units=16}
generate_sources
stamp=$(build/cargo/release/antt --version |
  sed -n 's/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p')
[ -n "$stamp" ] || { echo "error: can't read AnTT's source stamp" >&2; exit 1; }
mkdir -p "$workspace"
printf '%s\n' "pub const SOURCE: &[u8] = b\"$stamp\";" > "$workspace/antt_source_stamp.rs"
compute_cache_keys
cache_key_at_start=$CACHE_FULL_KEY
image_hash_at_start=$CACHE_EXPECTED_IMAGE
bootstrap/mounts/generate.sh

echo "Stage 1"
if [ "$given" ]; then
  compile "$given" build/stage1 compiler/cli/bootstrap
  link "$given" build/stage1 bootstrap
else
  compile_with_antt build/stage1/bootstrap
fi

echo "Stage 2"
compile_with_prover build/stage1/bootstrap build/stage2
build_image
link build/stage1/bootstrap build/stage2 rattle --image $image

echo "Stage 3"
optimize build/stage2/rattle build/stage3
link build/stage2/rattle build/stage3 rattle --image $image

for stage in 4 5; do
  echo "Stage $stage"
  optimize build/stage$((stage - 1))/rattle build/stage$stage -O3 --profile compiler/cli/rattle/profile.txt
  link build/stage$((stage - 1))/rattle build/stage$stage rattle --image $image
done

diff --recursive --brief build/stage4 build/stage5
rm -f build/rattle.image-hash
install_atomic build/stage5/rattle build/rattle

compute_cache_keys
if [ "$CACHE_EXPECTED_IMAGE" = "$image_hash_at_start" ]; then
  printf '%s\n' "$CACHE_EXPECTED_IMAGE" > build/.image-hash.tmp && mv -T build/.image-hash.tmp build/rattle.image-hash
else
  echo "warning: image inputs changed during bootstrap; not recording build/rattle.image-hash" >&2
fi
if [ -n "${RATTLE_COMPILER_CACHE:-}" ]; then
  if [ "$CACHE_FULL_KEY" = "$cache_key_at_start" ]; then
    cache_root=$(realpath -m "$RATTLE_COMPILER_CACHE")
    if [ -n "${RATTLE_PUBLISH_LATER:-}" ]; then
      # The caller publishes it once its proofs pass, with these arguments.
      printf '%s\n' "$CACHE_FULL_KEY" "$CACHE_COMPILER_ONLY_KEY" "$image_key" "$image" > "$RATTLE_PUBLISH_LATER"
    else
      publish_compiler_cache "$cache_root" build/rattle "$CACHE_FULL_KEY" "$CACHE_COMPILER_ONLY_KEY" "$image_key" "$image"
    fi
  else
    echo "warning: source inputs changed during bootstrap; not publishing RATTLE_COMPILER_CACHE entry" >&2
  fi
fi
echo "Stages 4 and 5 are equal. The compiler is build/rattle, and no theorem covers it."
sha256sum build/rattle
