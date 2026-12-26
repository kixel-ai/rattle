#!/usr/bin/env bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Fails unless a C program can link what build-static.sh makes of a few shims, and call antt through them.
# CC is a C compiler for TARGET, whose programs this machine can run.

set -euo pipefail
cd "$(dirname "$0")"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

./build-static.sh image/static/fixture/antt.shims "$work/libantt.a"
${CC:-cc} -Wl,--build-id=sha1 image/static/fixture/main.c "$work/libantt.a" -lpthread -lm -ldl -o "$work/program"
"$work/program" | tee "$work/output"
diff - "$work/output" <<< $'Host.Numbers\nHost.Types.T'
echo "The static library links and runs."
