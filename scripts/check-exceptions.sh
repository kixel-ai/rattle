#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Run from anywhere. BAZEL can include the proof driver's startup flags.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 scripts/check_exceptions.py "$@"
