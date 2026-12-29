#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Cargo runs its compiler through this. It builds even build scripts for musl, since the toolchain has
# that library and its linker. The machine's own would need a C compiler.

[[ " $* " != *" --emit="* || " $* " == *" --target"* ]] || set -- "$@" --target x86_64-unknown-linux-musl

# What guides or makes a profile of antt. It isn't among Cargo's flags because antt hashes those into its stamp,
# which has to be the same in the image as in `antt`, and in every checkout.
# -pgso=false: LLVM would otherwise compile for size what the profile seldom saw, which other proofs may run often.
if [[ " $* " == *" --emit="* ]]; then
  [ -z "${IMAGE_PROFILE:-}" ] || set -- "$@" "-Cprofile-use=$IMAGE_PROFILE" -Cllvm-args=-pgso=false
  [ -z "${COUNT_IN:-}" ] || set -- "$@" "-Cprofile-generate=$COUNT_IN"
fi

# antt words its linker option for a C compiler.
exec "${@/#link-arg=-Wl,/link-arg=}" -Clinker=rust-lld
