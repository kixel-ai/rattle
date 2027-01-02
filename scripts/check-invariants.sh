#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Fast, fail-closed repository invariants ratchet gate (Linux & macOS).
#
# Usage:
#   scripts/check-invariants.sh                 # Check current repo against merge base
#   scripts/check-invariants.sh --self-test     # Run self-test suite only
#   scripts/check-invariants.sh --with-self-test # Check current repo and run self-test suite
#   scripts/check-invariants.sh --base REF [--head REF]
set -euo pipefail

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if command -v python3 >/dev/null 2>&1; then
  exec python3 -B "$script_dir/check_invariants.py" "$@"
elif [[ -x "$script_dir/with-fhs" ]]; then
  exec "$script_dir/with-fhs" python3 -B "$script_dir/check_invariants.py" "$@"
else
  echo "error: python3 not found on PATH (failing closed)" >&2
  exit 127
fi
