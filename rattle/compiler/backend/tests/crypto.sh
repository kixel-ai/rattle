#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Check the same known answers through MIR and both x86-64 compilation paths.
set -euo pipefail
rattle=$(realpath -s "$RATTLE")
here=$(realpath -s "$(dirname "$0")")
core="$here/../../../library/core/src/lib.rt"
mkdir -p "$1"
cd "$1"

"$rattle" interface --library-crates core --crate-name core --output core.rti \
    --codegen-output core.rtc "$core"
"$rattle" mir --unproved --library-crates core --crate-name core --output core.rtm "$core"
"$rattle" mir --unproved --library-crates core --crate-name kat --output kat.rtm \
    --interface core.rti --codegen-interface core.rtc "$here/crypto.rt"
"$rattle" interpret --library-crates core --crate-name kat --output result core.rtm kat.rtm
grep -Fx 'returned 0' result || { cat result; exit 1; }

for mode in --baseline -O3; do
    "$rattle" build --unproved --library-crates core --crate-name kat --output kat "$mode" \
        "core=$core" "kat=$here/crypto.rt,core"
    ./kat
done
