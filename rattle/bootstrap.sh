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
#
# Given a compiler, as in `./bootstrap.sh build/rattle`, it has that build stage 1, which is much faster.
# That compiler is then trusted, and no stage has a theorem.

set -euo pipefail
shopt -s inherit_errexit

if [ "${1:-}" = --dev ]; then
  shift
  exec "$(dirname "$0")/bootstrap-dev.sh" "$@"
fi

given=${1:+$(realpath "$1")}
cd "$(dirname "$0")"
source bootstrap/steps.sh

compiler_cache_key() {
  local expected_antt expected_compiler expected_logic_sha256 expected_image_sha256
  expected_antt=$(build/cargo/release/antt --version | sed -n 's/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p')
  [ -n "$expected_antt" ] || { echo "error: missing AnTT source hash" >&2; exit 1; }
  expected_compiler=$(hash_compiler)
  hash_logic > build/cache-logic-hashes
  LC_ALL=C sort -u build/cache-logic-hashes -o build/cache-logic-hashes
  expected_logic_sha256=$(sha256sum build/cache-logic-hashes | cut -d' ' -f1)
  expected_image_sha256=$(hash_image)
  printf '%s-%s-%s-%s\n' "$expected_antt" "$expected_compiler" "$expected_logic_sha256" "$expected_image_sha256"
}

rm -rf build/stage{1..5}
[ "$given" ] || rm -f build/rattle
mkdir -p build/stage{1..5}

# antt trusts its cache, and two builds that share one overwrite each other's modules.
export ANTT_CACHE_DIR=$PWD/build/stage1/antt-cache

echo "Stage 0"
# With a compiler given, antt has little to do, so it isn't worth optimizing fully.
build_antt ${given:+--config profile.release.lto=false --config profile.release.codegen-units=16}
generate_sources
stamp=$(build/cargo/release/antt --version |
  sed -n 's/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p')
[ -n "$stamp" ] || { echo "error: can't read AnTT's source stamp" >&2; exit 1; }
mkdir -p "$workspace"
printf '%s\n' "pub const SOURCE: &[u8] = b\"$stamp\";" > "$workspace/antt_source_stamp.rs"
if [ -n "${RATTLE_COMPILER_CACHE:-}" ]; then
  cache_key_at_start=$(compiler_cache_key)
fi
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
install build/stage5/rattle build/rattle

if [ -n "${RATTLE_COMPILER_CACHE:-}" ]; then
  cache_key=$(compiler_cache_key)
  if [ "$cache_key" = "$cache_key_at_start" ]; then
    cache_root=$(realpath -m "$RATTLE_COMPILER_CACHE")
    mkdir -p "$cache_root"
    cache_tmp=$(mktemp -d "$cache_root/.rattle.XXXXXX")
    cache_entry="$cache_root/$cache_key"
    install -m 755 build/rattle "$cache_tmp/rattle"
    sha256sum "$cache_tmp/rattle" | cut -d' ' -f1 > "$cache_tmp/rattle.sha256"
    # Another worktree may have published this key while we were building.
    mv --no-clobber --no-target-directory "$cache_tmp" "$cache_entry" || [ -d "$cache_entry" ]
    rm -rf "$cache_tmp"
  else
    echo "warning: source inputs changed during bootstrap; not publishing RATTLE_COMPILER_CACHE entry" >&2
  fi
fi
echo "Stages 4 and 5 are equal. The compiler is build/rattle, and no theorem covers it."
sha256sum build/rattle
