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
case "${PGO:-0}" in
  0|1) ;;
  *) echo "error: PGO must be 0 or 1, got $PGO" >&2; exit 2 ;;
esac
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
mkdir -p $static/training
install -m 644 bootstrap/image/static/{Cargo.toml,lib.rs} bootstrap/image/allocator.rs ../antt/Cargo.lock $static
install -m 644 bootstrap/image/static/facade/Cargo.toml $static/facade
install -m 644 bootstrap/image/static/training/{Cargo.toml,main.rs} $static/training
install -m 644 "$shims" $static/antt.shims
ln -sfn ../../../../antt $static/antt
ln -sfn ../../../../compiler/antt-facade/src $static/facade/src
ln -sfn ../../../../compiler/antt-facade/tests $static/facade/tests
[ -z "${WORKSPACE_ONLY:-}" ] || exit 0

host_arch=$(rustc --print cfg | sed -n 's/^target_arch="\([^"]*\)"$/\1/p')
host_os=$(rustc --print cfg | sed -n 's/^target_os="\([^"]*\)"$/\1/p')
target_arch=$(rustc --print cfg --target "$target" | sed -n 's/^target_arch="\([^"]*\)"$/\1/p')
target_os=$(rustc --print cfg --target "$target" | sed -n 's/^target_os="\([^"]*\)"$/\1/p')

if [ "$target_arch" != "$host_arch" ] || [ "$target_os" != "$host_os" ]; then
  [ "${PGO:-0}" != 1 ] || {
    echo "error: PGO=1 needs a training binary that runs natively, but $target is $target_arch/$target_os on a $host_arch/$host_os host" >&2
    exit 2
  }
fi

cargo_env=(env -i -C "$static" PATH="$PATH" HOME="$HOME" RUSTFLAGS="$RUSTFLAGS")
[ -z "${CARGO_HOME:-}" ] || cargo_env+=("CARGO_HOME=$CARGO_HOME")
[ -z "${RUSTUP_HOME:-}" ] || cargo_env+=("RUSTUP_HOME=$RUSTUP_HOME")
[ -z "${RUSTUP_TOOLCHAIN:-}" ] || cargo_env+=("RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN")
[ -z "${DYLD_FALLBACK_LIBRARY_PATH:-}" ] || cargo_env+=("DYLD_FALLBACK_LIBRARY_PATH=$DYLD_FALLBACK_LIBRARY_PATH")
[ -z "${CARGO_BUILD_JOBS:-}" ] || cargo_env+=("CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS")

run_cargo() {
  local mode=$1 target_dir=$2 package=$3
  shift 3
  local -a env_vars=("RUSTC_WRAPPER=${RUSTC_WRAPPER:-}")
  if [ "$mode" != plain ]; then
    if [ "$mode" = generate ]; then
      env_vars+=("RUSTC_PGO_MODE=$mode" "RUSTC_PGO_PROFILE=$pgo_counts")
    else
      env_vars+=("RUSTC_PGO_MODE=$mode" "RUSTC_PGO_PROFILE=$pgo_profile")
    fi
  fi
  "${cargo_env[@]}" "${env_vars[@]}" cargo rustc --release --target "$target" --target-dir "$target_dir" \
    --package "$package" "$@"
}

if [ "${PGO:-0}" = 1 ]; then
  if [ -n "${CARGO_BUILD_JOBS:-}" ]; then
    case "$CARGO_BUILD_JOBS" in
      ''|*[!0-9]*|0)
        echo "error: CARGO_BUILD_JOBS must be a positive integer for PGO=1, got $CARGO_BUILD_JOBS" >&2
        exit 2
        ;;
    esac
  fi
  merge=${LLVM_PROFDATA:-$(rustc --print target-libdir)/../bin/llvm-profdata}
  [ -x "$merge" ] || {
    echo "error: there is no llvm-profdata at $merge. Run \`rustup component add llvm-tools\`, or set LLVM_PROFDATA to a compatible binary." >&2
    exit 2
  }

  pgo_root=$(absolute_path "$(mktemp -d build/cargo/static-pgo.XXXXXX)")
  trap 'rm -rf "$pgo_root"' EXIT
  pgo_profile=$pgo_root/antt.profdata
  pgo_counts=$pgo_root/counts
  training_target=$pgo_root/counting
  RUSTC_WRAPPER=$PWD/bootstrap/pgo-rustc.sh
  case "$target" in
    *-apple-darwin) run_cargo generate "$training_target" antt-static-training --bin training ;;
    *) run_cargo generate "$training_target" antt-static-training --bin training -- -Clink-arg=-Wl,--build-id=sha1 ;;
  esac
  ../antt/tools/pgo/train.sh "$training_target/$target/release/training" "$merge" "$pgo_profile"
  optimized_target=$pgo_root/optimized
  run_cargo use "$optimized_target" antt-static -- --print native-static-libs
  require_same_crates $static/Cargo.lock
  install -m 644 "$optimized_target/$target/release/libantt_static.a" "$output"
else
  run_cargo plain "$CARGO_TARGET_DIR" antt-static -- --print native-static-libs
  require_same_crates $static/Cargo.lock
  install -m 644 "$CARGO_TARGET_DIR/$target/release/libantt_static.a" "$output"
fi
