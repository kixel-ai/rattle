# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# shellcheck shell=bash
# Omit leading license and modification notices, retaining any shebang.
# Callers set pipefail. Propagate read errors even inside a key's && list.
below_the_license() {
  local it digest
  for it; do
    digest=$(sed -zE '
      s~^(#![^\n]*\n)?(//|#) Copyright [^\n]*\n(//|#) SPDX-[^\n]*\n\n~\1~
      s~^(#![^\n]*\n)?((//|#)( [^\n]*)?\n)*(//|#) Modified by (Anthropic|Kixel)[^\n]*\n((//|#) See NOTICE[^\n]*\n)?\n~\1~
    ' <"$it" | command sha256sum) || return 1
    printf '%s  %s\0' "${digest%% *}" "$it" || return 1
  done
}
