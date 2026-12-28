#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# train.sh: remakes antt.profdata.gz, which guides rustc when it builds the image.
#
# It builds antt with counters, and has it check antt's own libraries. It needs the llvm-profdata of
# rustc's own LLVM: `rustup component add llvm-tools`, in ../../../antt.

set -euo pipefail
cd "$(dirname "$0")/../.."
source bootstrap/steps.sh

merge=$(cd ../antt && rustc --print target-libdir)/../bin/llvm-profdata
[ -x "$merge" ] || { echo "error: there is no $merge; run \`rustup component add llvm-tools\` in antt" >&2; exit 1; }

training=build/cargo/training
# Cargo doesn't know of the counters, so this folder is for them alone.
counting=build/cargo/counting
mkdir -p $training
install -m 644 bootstrap/image/training/{Cargo.toml,main.rs} bootstrap/image/{allocator,memory}.rs ../antt/Cargo.lock $training
ln -sfn ../../../../antt $training/antt

cargo_in_workspace $training $counting COUNT_IN="$PWD/$counting/unused" -- --bin training -- -Clink-arg=--build-id=sha1
../antt/tools/pgo/train.sh "$counting/$musl/release/training" "$merge" $training/antt.profdata
# -n leaves out the time.
gzip -9nc $training/antt.profdata > bootstrap/image/antt.profdata.gz
ls -l bootstrap/image/antt.profdata.gz
