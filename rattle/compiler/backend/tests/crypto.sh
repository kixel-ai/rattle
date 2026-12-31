#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Check the same known answers through MIR and both x86-64 compilation paths.
set -euo pipefail
rattle=$(realpath -s "$RATTLE")
here=$(realpath -s "$(dirname "$0")")
core="$here/../../../library/core/src/lib.rt"
mkdir -p "$1"
cd "$1"

"$rattle" interface --library-crates core --crate-name core --output core.interface \
    --codegen-output core.codegen-interface "$core"
"$rattle" mir --unproved --library-crates core --crate-name core --output core.mir "$core"
"$rattle" mir --unproved --library-crates core --crate-name kat --output kat.mir \
    --interface core.interface --codegen-interface core.codegen-interface "$here/crypto.rt"
"$rattle" interpret --library-crates core --crate-name kat --output result core.mir kat.mir
grep -Fx 'returned 0' result || { cat result; exit 1; }

for mode in --baseline -O3; do
    "$rattle" build --unproved --library-crates core --crate-name kat --output kat "$mode" \
        "core=$core" "kat=$here/crypto.rt,core"
    ./kat
done
