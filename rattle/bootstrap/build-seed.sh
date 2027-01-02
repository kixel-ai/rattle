#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

# build-seed.sh [--reuse-image-cache] CACHE_ROOT COMMIT OUTPUT: builds COMMIT's own compiler as a seed, when the cache has none for it.
#
# It starts from the nearest first-parent ancestor in the cache, and runs COMMIT's bootstrap-dev.sh in a detached
# worktree. One stage is enough: the seed only has to accept what COMMIT's compiler accepts, and the bootstrap that
# uses it compares stages 4 and 5, which don't depend on the seed. If COMMIT is more than one migration step away
# (see README.md), it builds each commit between that changed the compiler, in order, and then COMMIT.

set -euo pipefail
shopt -s inherit_errexit
image_flags=()
[ "${1:-}" != --reuse-image-cache ] || { image_flags=("$1"); shift; }
[ $# -eq 3 ] || { echo "usage: $0 [--reuse-image-cache] CACHE_ROOT COMMIT OUTPUT" >&2; exit 2; }
cache_root=$(realpath "$1") commit=$2 output=$(realpath -m "$3")

cd "$(dirname "$0")/.."
source bootstrap/steps.sh

nearest=$(nearest_cached_seed "$cache_root" "$commit") ||
  { echo "error: no first-parent ancestor of $commit has a verified seed in $cache_root" >&2; exit 1; }
ancestor=${nearest%% *} ancestor_seed=${nearest#* }

mkdir -p build
work=$(mktemp -d "$PWD/build/seed-worktree.XXXXXX")
tree=$work/tree
cleanup() {
  git worktree remove --force "$tree" 2> /dev/null || true
  rm -rf "$work"
  git worktree prune
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# build_step COMMIT SEED OUTPUT. The hashes come from COMMIT's own steps.sh, which put them into its compiler.
build_step() {
  echo "Building the compiler of $1 from $2" >&2
  if [ -e "$tree" ]; then
    git -C "$tree" checkout --quiet --detach "$1"
  else
    git worktree add --quiet --detach "$tree" "$1"
  fi || return 1
  # An O3 seed compiles its successor many times faster than a baseline one (docs/bootstrap-spike.md). Older commits
  # can only build the latter.
  local flags=()
  ! grep -q -e --optimize "$tree/rattle/bootstrap-dev.sh" || flags=(--optimize "${image_flags[@]}")
  # Cargo trusts file times, so this tree can't share the caller's target folder.
  env -u RATTLE_DEV_CARGO_TARGET_DIR -u CARGO_TARGET_DIR -u RUSTFLAGS -u RUSTC_WRAPPER -u ANTT_CACHE_DIR \
    RATTLE_COMPILER_CACHE="$cache_root" "$tree/rattle/bootstrap-dev.sh" "${flags[@]}" "$2" >&2 || return 1
  env -u RUSTFLAGS -C "$tree/rattle" bash -euo pipefail -c '
    shopt -s inherit_errexit
    source bootstrap/steps.sh
    antt=$(build/cargo/release/antt --version | sed -n "s/.*build src-\([[:xdigit:]]\{64\}\)\..*/\1/p")
    if declare -F compiler_version > /dev/null; then
      compiler_version > "$1/expected-version"
      check_rattle_stamps "$PWD/build/rattle-dev" "$antt" "$1/expected-version"
    else
      # A commit from before `rattle version` compares the logic and the compiler apart.
      compiler=$(hash_compiler)
      hash_logic | LC_ALL=C sort -u > "$1/expected-logic"
      check_rattle_stamps "$PWD/build/rattle-dev" "$antt" "$1/expected-logic" "$compiler"
    fi
  ' _ "$work" >&2 || return 1
  install_atomic "$tree/rattle/build/rattle-dev" "$3" && cmp "$tree/rattle/build/rattle-dev" "$3" >&2
}

if ! build_step "$commit" "$ancestor_seed" "$output"; then
  steps=() parent=$ancestor
  commits=$(git rev-list --first-parent --reverse "$ancestor..$commit")
  for next in $commits; do
    ! commit_diff_changes_compiler "$parent" "$next" || steps+=("$next")
    parent=$next
  done
  # COMMIT may only call from core what an earlier step taught, which changes no compiler source.
  [ "${steps[*]: -1}" = "$commit" ] || steps+=("$commit")
  [ ${#steps[@]} -gt 1 ] ||
    { echo "error: the seed of $ancestor can't build $commit, and no step lies between them" >&2; exit 1; }
  echo "The seed of $ancestor can't build $commit directly, so this takes ${#steps[@]} steps" >&2
  seed=$ancestor_seed
  for next in "${steps[@]}"; do
    build_step "$next" "$seed" "$work/seed-$next" || { echo "error: can't build the seed of $next" >&2; exit 1; }
    seed=$work/seed-$next
  done
  install_atomic "$seed" "$output"
fi
echo "Built the seed of $commit" >&2
