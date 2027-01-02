#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Fails if crates.sh differs from Bazel's graph, or if the compiler's stamp leaves out one of its crates.
set -euo pipefail
cd "$(dirname "$0")/.."
source bootstrap/steps.sh

listed=$(bootstrap/list-crates.sh)
diff -u bootstrap/crates.sh - <<< "$listed" || {
  echo "error: bootstrap/crates.sh differs from Bazel. bootstrap/list-crates.sh says how to remake it" >&2
  exit 1
}

# The stamp can't cover the crate that has it.
compiler=$(crates compiler/cli/rattle)
hashed=$(bazel query --noshow_progress --output=xml //compiler/cli:bootstrap_sources |
  sed -n '/<list name="srcs">/,/<\/list>/ s|.*<label value="//\(.*\)_files"/>.*|\1|p' |
  awk -F '[/:]' '{ if ($NF == $(NF - 1)) sub(":.*", ""); print }')
diff <(grep -vx compiler/cli/source-hash:compiler_source <<< "$compiler" | LC_ALL=C sort) <(LC_ALL=C sort <<< "$hashed") || {
  echo "error: //compiler/cli:bootstrap_sources differs from the compiler's crates" >&2
  exit 1
}
echo "checked ${#crate_names[@]} bootstrap crates against Bazel"
