#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Exercise claim.sh and recheck.sh against the compiler's actual proof caches.
set -euo pipefail
cd "$(dirname "$0")/../.."
bazel build --define checked=off --//bazel:keep_proof_caches=true //tests/programs/cat
paths=$(bootstrap/recheck/caches.sh tests/programs/cat)
mapfile -t caches <<< "$paths"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
WORK=$work bootstrap/recheck/recheck.sh cat - "${caches[@]}"
grep -Fx passed "$work/claim.listing"
grep -Fx passed "$work/final.listing"
