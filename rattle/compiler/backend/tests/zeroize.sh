#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Inspect the dead local without giving the optimizer a reason to keep its contents.
# The executable separately checks observable writes through the safe slice API.
set -euo pipefail
rattle=$(realpath -s "$RATTLE")
here=$(realpath -s "$(dirname "$0")")
core="$here/../../../library/core/src/lib.rt"
mkdir -p "$1"
cd "$1"

for mode in baseline quick optimizing; do
    case $mode in
        baseline) options=(--baseline) ;;
        quick) options=() ;;
        optimizing) options=(-O3) ;; # Includes the MIR optimizer.
    esac
    "$rattle" build --unproved --notes --library-crates core,os --crate-name os --output "$mode" \
        "${options[@]}" "core=$core" "os=$here/zeroize.rt,core" 2> notes || { cat notes; exit 1; }
    if grep -F 'os::dead_local' notes; then exit 1; fi
    "./$mode"
    objdump --no-show-raw-insn -d --disassemble=os::dead_local "$mode" > code
    # Runtime Fill takes (pointer, byte, length). Ignore the earlier fill with 0xa5.
    # O3 widens the wipe to two contiguous zero stores over the initialized array.
    awk -v mode="$mode" '
        /mov +\$0x0,%esi|xor +%esi,%esi/ { zero = 1 }
        zero && /mov +\$0x20,%edx/ { length_set = 1 }
        length_set && /call +.*<rattle_fill>/ { filled = 1 }
        /movabs +\$0xa5a5a5a5a5a5a5a5,/ { secret = 1 }
        secret && /vxorps +%xmm0,%xmm0,%xmm0/ { clear = 1 }
        clear && /vmovups +%xmm0,-0x38\(%rsp\)/ { first = 1 }
        first && /vmovups +%xmm0,-0x28\(%rsp\)/ { second = 1 }
        /ret/ { ok = (mode == "optimizing" ? second : filled); exit }
        END { exit !ok }
    ' code || { echo "$mode failed to wipe the dead local"; cat code; exit 1; }
done
