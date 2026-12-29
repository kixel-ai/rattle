#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# train.sh PROGRAM LLVM_PROFDATA PROFILE [CORE]: has PROGRAM, an antt built with counters, check antt's own libraries, and writes the counts to PROFILE.
# CORE, an antt-core built with counters, checks the checked files again.
set -euo pipefail
absolute_path() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s/%s\n' "$(cd "$(dirname "$1")" && pwd -P)" "$(basename "$1")" ;;
  esac
}
program=$(absolute_path "$1")
merge=$(absolute_path "$2")
profile=$(absolute_path "$3")
core=${4:-}
if [ -n "$core" ]; then
  core=$(absolute_path "$core")
fi
if [ -n "${CARGO_BUILD_JOBS:-}" ]; then
  case "$CARGO_BUILD_JOBS" in
    ''|*[!0-9]*|0)
      echo "error: CARGO_BUILD_JOBS must be a positive integer, got $CARGO_BUILD_JOBS" >&2
      exit 2
      ;;
    *) jobs=$CARGO_BUILD_JOBS ;;
  esac
else
  # Keep the historical all-at-once training when no build bound was requested.
  jobs=0
fi
work=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null || true; wait; rm -rf "$work"' EXIT
# Project files name libraries by relative paths, which Bazel's links would lead astray.
cp -rL "$(dirname "$0")"/../../{lib,port} "$work"

folders=()
pids=()
for folder in "$work"/{lib,lib/native-text,lib/reals-classical,port/*}/; do
  folder=${folder%/}
  # One thread each, since threads overwrite each other's counts.
  ANTT_CACHE_DIR=$folder/cache LLVM_PROFILE_FILE=$work/%p.profraw \
    "$program" check -j 1 "$folder" >"$folder/log" 2>&1 &
  pids+=($!)
  folders+=("${folder#"$work"/}")
  if [ "$jobs" -gt 0 ] && [ ${#pids[@]} -ge "$jobs" ]; then
    for index in "${!pids[@]}"; do
      if wait "${pids[$index]}"; then
        :
      else
        status=$?
        echo "\`antt check ${folders[$index]}\` ended with status $status, so there is no profile. Its last lines:" >&2
        tail -n 20 "$work/${folders[$index]}/log" >&2
        exit 1
      fi
    done
    pids=()
    folders=()
  fi
done
for index in "${!pids[@]}"; do
  if wait "${pids[$index]}"; then
    :
  else
    status=$?
    echo "\`antt check ${folders[$index]}\` ended with status $status, so there is no profile. Its last lines:" >&2
    tail -n 20 "$work/${folders[$index]}/log" >&2
    exit 1
  fi
done
if [ -n "$core" ]; then
  pids=()
  again=()
  for folder in "$work"/{lib,lib/native-text,lib/reals-classical,port/*}/; do
    folder=${folder%/}
    LLVM_PROFILE_FILE=$work/%p.profraw "$core" --kernel both --allow-native-ext nat,char,string \
      --allow-axioms Prim.Axiom.lem,Prim.Axiom.ac "$folder/cache" >"$folder/log" 2>&1 &
    pids+=($!)
    again+=("${folder#"$work"/}")
    if [ "$jobs" -gt 0 ] && [ ${#pids[@]} -ge "$jobs" ]; then
      for index in "${!pids[@]}"; do
        if wait "${pids[$index]}"; then
          :
        else
          status=$?
          echo "\`antt-core\` on the checked files of ${again[$index]} ended with status $status, so there is no profile. Its last line:" >&2
          tail -n 1 "$work/${again[$index]}/log" >&2
          exit 1
        fi
      done
      pids=()
      again=()
    fi
  done
  for index in "${!pids[@]}"; do
    if wait "${pids[$index]}"; then
      :
    else
      status=$?
      echo "\`antt-core\` on the checked files of ${again[$index]} ended with status $status, so there is no profile. Its last line:" >&2
      tail -n 1 "$work/${again[$index]}/log" >&2
      exit 1
    fi
  done
fi
# -sparse: a function that never ran is compiled as without a profile.
"$merge" merge -sparse -o "$profile" "$work"/*.profraw
