#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

set -euo pipefail
# Check the very bytes that will be run, even if a bootstrap publishes a new compiler concurrently.
cp "$1" "$3"
if ! "$3" version > "$3.version" 2>/dev/null || ! cmp -s "$2" "$3.version"; then
  echo "error: stale compiler $1. Run ./bootstrap.sh build/rattle to rebuild it." >&2
  echo "After an edit to library/ alone, or for a bisection, --//bazel:allow_stale_rattle=true takes it as it is." >&2
  exit 1
fi
rm "$3.version"
