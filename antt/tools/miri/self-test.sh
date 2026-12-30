#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

set -euo pipefail
cd "$(dirname "$0")/../.."
source tools/miri/below-the-license.sh

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
fail() { echo "Miri key self-test: $*" >&2; exit 1; }

# Check both the retained bytes and the exact filename in each hash record.
expect_hash() {
  local digest
  digest=$(printf '%s' "$1" | command sha256sum)
  printf '%s  %s\0' "${digest%% *}" "$2" >"$work/expected"
  below_the_license "$2" >"$work/actual"
  cmp "$work/expected" "$work/actual" || fail "wrong digest or filename for $2"
}

file="$work/"$'a file * [1]\nwith a newline'
printf 'value' >"$file"
expect_hash value "$file"
printf '#!/bin/sh\n# Copyright 2026 Example\n# SPDX-License-Identifier: Apache-2.0\n\n# Modified by Anthropic\n# See NOTICE for details\n\nvalue\n' >"$file"
expect_hash $'#!/bin/sh\nvalue\n' "$file"
printf '// Copyright 2026 Example\n// SPDX-License-Identifier: Apache-2.0\n\nvalue\n' >"$file"
expect_hash $'value\n' "$file"
printf '// Original license\n// Modified by Kixel\n// See NOTICE\n\nvalue\n' >"$file"
expect_hash $'value\n' "$file"

# Exercise the devloop check on standalone keys without touching the checkout.
crates=(crates/antt-appendvec kernels/judge kernels/proved)
mkdir -p "$work"/{crates,kernels,tools/miri}
cp tools/miri/{below-the-license,check}.sh "$work/tools/miri/"
cp rust-toolchain.toml "$work/"
if [[ -f tools/workspace/workspace.toml ]]; then
  cp tools/workspace/workspace.toml "$work/Cargo.toml"
  cp tools/workspace/workspace.lock "$work/Cargo.lock"
else
  cp Cargo.toml Cargo.lock "$work/"
fi
# Copy the contents of symlinked inputs such as appendvec's sha_ni.rs.
for crate in "${crates[@]}"; do cp -RL "$crate" "$work/$crate"; done
cd "$work"
special=$'crates/antt-appendvec/file *\nname'
printf 'test\n' >"$special"
for crate in "${crates[@]}"; do
  bash "$crate/miri.sh" key >"$crate/miri-checked"
done
bash tools/miri/check.sh >/dev/null
printf 'changed\n' >"$special"
if bash tools/miri/check.sh >/dev/null; then fail "accepted changed appendvec file"; fi
printf 'test\n' >"$special"

printf '\n# change the helper at the same path\n' >>tools/miri/below-the-license.sh
for crate in "${crates[@]}"; do
  key=$(bash "$crate/miri.sh" key)
  [[ "$key" != "$(<"$crate/miri-checked")" ]] || fail "$crate ignored helper edit"
done
ln -s missing crates/antt-appendvec/broken
if bash crates/antt-appendvec/miri.sh key >/dev/null 2>&1; then fail "accepted dangling link"; fi
echo "   ok — Miri key self-test"
