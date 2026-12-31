#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Checks that no step runs out of stack on source that nests deeply. It runs no code that the compiler emits.
set -euo pipefail

rattle=$(realpath -s "$RATTLE")
here=$(realpath -s "$(dirname "$0")")
mkdir -p "$1"
cd "$1"
"$here/deep" . 20000

# step STEP CRATE EXTENSION ARGUMENT...
step() {
  local options=(--max-type-depth 30000)
  case $1 in link | build) options+=(--stack-size 100000000) ;; esac
  case $1 in link | export | interpret) ;; *) options+=(--library-crates core) ;; esac
  "$rattle" "$1" --crate-name "$2" "${options[@]}" --output "$2.$3" "${@:4}"
}

# compile CRATE ARGUMENT...
compile() {
  step interface "$1" rti --codegen-output "$1.rtc" "${@:2}"
  step object "$1" rto --unproved --baseline "${@:2}"
  step mir "$1" rtm --unproved "${@:2}"
  step bodies "$1" rtb "${@:2}"
  step export "$1" rtg "$1.rtb"
}

compile core "$here/../../library/core/src/lib.rt"
core=(--interface core.rti --codegen-interface core.rtc)

for source in accepted_*.rt; do
  echo "$source"
  compile app "${core[@]}" "$source"
  step link app linked --unproved core.rto app.rto
  step object app rts --unproved app.rtb core.rtg
  step build app optimized --unproved -O3 --whole-program --threads 1 core=core.rti app=app.rti
  step interpret app outcome core.rtm app.rtm
  grep -qx 'returned 0' app.outcome
done

for source in refused_*.rt; do
  echo "$source"
  status=0
  step object app rto --unproved --baseline "${core[@]}" "$source" 2> errors || status=$?
  [ $status = 1 ]
done
