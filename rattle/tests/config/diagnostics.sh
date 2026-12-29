#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Fault injection is confined to interpret. Optimizer notes go only to stderr.
set -euo pipefail

rattle=$(realpath -s "$RATTLE")
logic=(--logic-hashes "$(realpath -s "$LOGIC_HASHES")")
work=$1
shift
while (($#)); do
    logic+=(--logic "$1=$(realpath -s "$2")")
    shift 2
done
mkdir -p "$work"
cd "$work"

step() {
    "$rattle" "$1" --crate-name app --output "$2" "${@:3}"
}

for name in build interface codegen-interface shims mir bodies export object imports link \
            expand logic contracts theorem typing verdict test-list; do
    extra=()
    case "$name" in build|link) extra+=(--unproved) ;; esac
    if step "$name" refused "${extra[@]}" --unreliable 2> errors; then
        echo "$name accepted --unreliable" >&2
        exit 1
    fi
    grep -Fxq "error: \`$name\` doesn't take \`--unreliable\` with these options" errors || { cat errors; exit 1; }
done

# This recursive call stays in the loop despite the inlining hint.
cat > app.rt <<'END'
#[inline(always)]
fn step(x: bool) -> bool { if x { false } else { step(true) } }
fn main() -> u8 {
    let mut x = true;
    while x { x = step(x); }
    7
}
END
step mir mir app.rt
step interpret outcome --unreliable mir
grep -qx 'returned 7' outcome

# O3 normally suppresses per-function notes for a library crate.
same_bytes() {
    step "$1" "$2" "${@:3}" > stdout 2> stderr || { cat stderr >&2; exit 1; }
    step "$1" "$2.notes" --notes "${@:3}" > stdout.notes 2> stderr.notes || { cat stderr.notes >&2; exit 1; }
    cmp "$2" "$2.notes"
    cmp /dev/null stdout
    cmp /dev/null stdout.notes
}

step bodies bodies app.rt
same_bytes object object -O3 --library-crates app bodies
cmp /dev/null stderr
grep -F 'note: `app::step` stays a call in `app::main`' stderr.notes
same_bytes build built -O3 --threads 1 --unproved app=app.rt

# Check the shared logic once for both verdicts and their MIR.
step logic logic --threads 8 "${logic[@]}"
logic+=(--checked-logic logic)
step contracts contracts "${logic[@]}" app.rt
step theorem theorem "${logic[@]}" --contracts contracts app.rt
same_bytes verdict executable "${logic[@]}" --bodies bodies theorem

# A verdict that writes its MIR compiles nothing.
step verdict verified.mir "${logic[@]}" --mir theorem
for words in --notes '--bodies bodies'; do
    if step verdict refused "${logic[@]}" --mir $words theorem 2> errors; then exit 1; fi
    grep -qF "doesn't take \`${words%% *}\`" errors
done
