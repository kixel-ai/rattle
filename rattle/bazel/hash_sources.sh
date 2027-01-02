#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Prints a deterministic digest of file names and contents. Generated and
# external prefixes are reduced to their repository-relative names.
set -euo pipefail
export LC_ALL=C
sha256sum -- "$@" |
  sed -E 's#  (bazel-out/[^/]+/bin/)?(external/[^/]+/)?#  #; s#  (\.\./antt/|build/|.*/generated/)#  #' |
  sort | sha256sum | cut -d' ' -f1
