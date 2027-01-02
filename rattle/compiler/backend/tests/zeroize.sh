#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Inspect the dead local without giving the optimizer a reason to keep its contents.
# The executable separately checks which bytes a wipe writes.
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
    # Runtime Fill takes (pointer, byte, length). The last fill has to be the wipe, not the one with 0xa5.
    # O3 widens the wipe to two contiguous zero stores over the initialized array. They count only
    # after the last store of the secret, since an earlier one would leave it in memory.
    awk -v mode="$mode" '
        /mov +\$0x0,%esi|xor +%esi,%esi/ { zero = 1 }
        zero && /mov +\$0x20,%edx/ { length_set = 1 }
        length_set && /call +.*<rattle_fill>/ { wipes = 1 }
        /call +.*<rattle_fill>/ { filled = wipes; zero = length_set = wipes = 0 }
        /movabs +\$0xa5a5a5a5a5a5a5a5,/ { split($3, op, ","); secret = op[2] }
        secret && $2 != "movabs" {
            split($3, op, ",")
            if ($2 == "mov" && op[1] == secret && op[2] ~ /\(%rsp\)/) {
                slot[++count] = op[2]
                delete wiped
                filled = 0
            }
            # For instance, lea may reuse the register for the address of this local.
            if (op[2] == secret) secret = ""
        }
        $2 == "vxorps" {
            split($3, op, ",")
            if (op[1] == op[2]) clear = op[3]
        }
        clear && $2 == "vmovups" {
            split($3, op, ",")
            if (op[1] == clear) wiped[op[2]] = 1
        }
        /ret/ {
            both = count == 4 && slot[1] != slot[3] && wiped[slot[1]] && wiped[slot[3]]
            ok = (mode == "optimizing" ? both : filled)
            exit
        }
        END { exit !ok }
    ' code || { echo "$mode failed to wipe the dead local"; cat code; exit 1; }
done
