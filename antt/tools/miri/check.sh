#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

set -euo pipefail
cd "$(dirname "$0")/../.."

# Require a digest even if both reads fail and produce empty strings.
for crate in crates/antt-appendvec kernels/judge kernels/proved; do
  MIRI_KEY=$(bash "$crate/miri.sh" key) || MIRI_KEY=""
  MIRI_RECORD=$(head -n 1 "$crate/miri-checked") || MIRI_RECORD=""
  if [[ ! "$MIRI_KEY" =~ ^[0-9a-f]{64}$ || "$MIRI_KEY" != "$MIRI_RECORD" ]]; then
    echo "THE MIRI RECORD IS STALE — $crate/miri-checked, the record of the last Miri run over that crate, no longer matches this tree."
    echo "It covers tools/miri/below-the-license.sh and every file under crates/antt-appendvec but what Bazel alone reads (of antt-judge: src/raw.rs, its tests and miri.sh; of antt-proved: what its miri.sh names); the edition, the [profile.*] settings and the libc entry in Cargo.toml; libc's version in Cargo.lock; the compiler's version (rustc --version)."
    echo "If your change touches none of these, nothing is wrong with your change: the toolchain has moved since the record was made."
    echo "The remedy is the same either way. On a Linux machine whose toolchain has Miri (crates/antt-appendvec/miri.sh says how to get it), run"
    echo "    bash $crate/miri.sh"
    echo "(about four minutes), and land the two-line $crate/miri-checked it rewrites: with your change if it touched any of the above, as a change of its own otherwise."
    exit 1
  fi
  echo "   ok — $(sed -n 2p "$crate/miri-checked")"
done
