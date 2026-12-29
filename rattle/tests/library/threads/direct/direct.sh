#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Checks what core's atomic fetches are in MIR.
set -euo pipefail

here=tests/library/threads/direct
[ "$("$here/direct" library/core/src/lib.rt "$TEST_TMPDIR/core.rtm")" = '64 fetches' ]
