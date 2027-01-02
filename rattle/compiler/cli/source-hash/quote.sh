#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

set -eu
read -r compiler antt logic
[[ $compiler =~ ^[a-f0-9]{16}$ && $antt =~ ^[a-f0-9]{64}$ && $logic =~ ^[a-f0-9]{64}$ ]]
printf 'pub const HASH: &[u8] = b"%s";\n' "$compiler"
printf 'pub const VERSION: &[u8] = b"%s %s %s\\n";\n' "$compiler" "$antt" "$logic"
