#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# caches.sh FOLDER: lists, in order, the caches that `bazel build //FOLDER` left as it proved that program.
# The build must use --//bazel:keep_proof_caches=true from its first proof action.

set -euo pipefail
cd "$(dirname "$0")/../.."
source bootstrap/steps.sh
bin=$(realpath "${BIN:-bazel-bin}")

target=$bin/${1%:*}/$(name "$1")
[ -d "$target.verdict.cache" ] || {
  echo "caches.sh: $target.verdict.cache is missing; rebuild $1 with --//bazel:keep_proof_caches=true from the first proof build" >&2
  exit 1
}

printf '%s\n' "$bin/bazel/checked_linux_logic"
for logic in "$bin"/compiler/*logic; do
  [ -d "$logic" ] && printf '%s\n' "$logic"
done
know_crates "$1"
listed=$(crates "$1")
for crate in $listed; do
  own=$bin/${crate%:*}/$(name "$crate")
  # A verdict type checks its own part of each crate of the library.
  for step in contracts theorem $([[ $crate = library/* ]] || echo typing) verdict; do
    [ ! -d "$own.$step.cache" ] || echo "$own.$step.cache"
  done
done
