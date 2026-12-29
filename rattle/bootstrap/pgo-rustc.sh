#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# RUSTC_WRAPPER for the opt-in static-library PGO build. Keeping these flags here, instead of in
# RUSTFLAGS, means that Cargo's build-script environment (and ANTT_SOURCE_STAMP) is unchanged.
set -euo pipefail

case "${RUSTC_PGO_MODE:-}" in
  generate)
    [ -n "${RUSTC_PGO_PROFILE:-}" ] || {
      echo "error: RUSTC_PGO_PROFILE is required for PGO generation" >&2
      exit 2
    }
    set -- "$@" "-Cprofile-generate=${RUSTC_PGO_PROFILE}"
    ;;
  use)
    [ -n "${RUSTC_PGO_PROFILE:-}" ] || {
      echo "error: RUSTC_PGO_PROFILE is required for PGO use" >&2
      exit 2
    }
    set -- "$@" "-Cprofile-use=${RUSTC_PGO_PROFILE}" "-Cllvm-args=-pgso=false"
    ;;
  "")
    ;;
  *)
    echo "error: unsupported RUSTC_PGO_MODE=$RUSTC_PGO_MODE" >&2
    exit 2
    ;;
esac

exec "$@"
