#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# build-static.sh SHIMS OUTPUT: compiles antt, its facade and these shims to a static library, with stable Rust.
#
# SHIMS is the antt.shims that export-compiler-mir.sh writes. TARGET is Rust's name for the platform, by default
# this machine's. WORKSPACE_ONLY=1 stops before the build, and leaves the workspace in build/cargo/static.

set -euo pipefail
# macOS ships Bash 3, which does not have this Bash 4 option.
shopt -s inherit_errexit 2>/dev/null || true

[ $# = 2 ] || { echo "usage: $0 SHIMS OUTPUT" >&2; exit 2; }
absolute_path() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s/%s\n' "$(cd "$(dirname "$1")" && pwd -P)" "$(basename "$1")" ;;
  esac
}
shims=$(absolute_path "$1")
mkdir -p "$(dirname "$2")"
output=$(absolute_path "$2")
cd "$(dirname "$0")/.."
source bootstrap/steps.sh
export CARGO_TARGET_DIR="$PWD/build/cargo/static-target"
# That one builds even build scripts for x86-64.
unset RUSTC_WRAPPER

target=${TARGET:-$(rustc --print host-tuple)}
# rust-objcopy shipped with the Apple Rust toolchain loads LLVM from the toolchain's top-level
# lib directory. Keep that path when cargo is run through the clean environment below.
if [ "$(uname -s)" = Darwin ] && [[ "$target" == *-apple-darwin ]]; then
  DYLD_FALLBACK_LIBRARY_PATH=${DYLD_FALLBACK_LIBRARY_PATH:-$(rustc --print sysroot)/lib}
fi
static=build/cargo/static
require_plain_files "$shims"

# As in lay_out_image, the paths in the crates' symbols are relative only inside the workspace.
mkdir -p $static/facade
install -m 644 bootstrap/image/static/{Cargo.toml,lib.rs} bootstrap/image/allocator.rs ../antt/Cargo.lock $static
install -m 644 bootstrap/image/static/facade/Cargo.toml $static/facade
install -m 644 "$shims" $static/antt.shims
ln -sfn ../../../../antt $static/antt
ln -sfn ../../../../compiler/antt-facade/src $static/facade/src
ln -sfn ../../../../compiler/antt-facade/tests $static/facade/tests
[ -z "${WORKSPACE_ONLY:-}" ] || exit 0

# As in build_image, it gets none of the caller's variables, but for the choice of a toolchain.
env -i -C $static PATH="$PATH" HOME="$HOME" RUSTFLAGS="$RUSTFLAGS" ${CARGO_HOME:+"CARGO_HOME=$CARGO_HOME"} \
  ${CARGO_BUILD_JOBS:+"CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"} \
  ${RUSTUP_HOME:+"RUSTUP_HOME=$RUSTUP_HOME"} ${RUSTUP_TOOLCHAIN:+"RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN"} \
  ${DYLD_FALLBACK_LIBRARY_PATH:+"DYLD_FALLBACK_LIBRARY_PATH=$DYLD_FALLBACK_LIBRARY_PATH"} \
  cargo rustc --release --target "$target" --target-dir "$CARGO_TARGET_DIR" --package antt-static -- --print native-static-libs
require_same_crates $static/Cargo.lock
install -m 644 "$CARGO_TARGET_DIR/$target/release/libantt_static.a" "$output"
