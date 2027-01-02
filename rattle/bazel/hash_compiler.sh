#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# ANTT_HASH LOGIC_HASHES SOURCE... -> compiler antt logic stamps.
# The source list is the compiler's Rattle sources and the Rust AnTT facade. AnTT
# itself is represented by its independently computed source stamp.
set -euo pipefail

antt=$(tr -d '\n' < "$1")
logic=$(sha256sum < "$2")
shift 2
files=()
for file; do
  case "$file" in *.rt|*.rs) files+=("$file") ;; esac
done
sources=$("$(dirname "$0")/hash_sources.sh" "${files[@]}")
[[ $antt =~ ^[a-f0-9]{64}$ ]] || { echo "invalid AnTT source stamp" >&2; exit 1; }
[[ $logic =~ ^[a-f0-9]{64} ]] || { echo "invalid stated-logic stamp" >&2; exit 1; }
# Keep the 16-digit compiler header while making its input tuple explicit.
compiler=$(printf '%s\n' "$sources" "$antt" "${logic%% *}" | sha256sum)
printf '%s %s %s\n' "${compiler:0:16}" "$antt" "${logic%% *}"
