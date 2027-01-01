#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Checks `--diagnostic-format json` on builds: the report has each error's kind and place, the text and the exit status
# are as without it, and it is refused where standard output has another use.
set -euo pipefail

rattle=$(realpath -s "$RATTLE")
rm -rf "$1/diagnostics"
mkdir -p "$1/diagnostics"
cd "$1/diagnostics"

# build FILE OPTION...: compiles FILE as crate `app`, which is its own library, so that no build waits for core. Its status goes to `status`.
build() {
    status=0
    "$rattle" build --unproved --library-crates app --crate-name app --output app.out "${@:2}" "app=$1" \
        > output 2> errors || status=$?
}

# reports FILE STATUS DOCUMENT: standard output is that document, and the rest is as in a build that isn't asked for it.
reports() {
    build "$1"
    [[ ! -s output ]] || { echo "$1: the plain build wrote to standard output:"; cat output; exit 1; }
    mv errors plain
    local expected_status=$status
    build "$1" --diagnostic-format text
    [[ ! -s output && $status == "$expected_status" ]]
    cmp errors plain
    build "$1" --diagnostic-format json
    [[ $status == "$2" && $status == "$expected_status" ]] || { echo "$1: exit status $status"; cat errors; exit 1; }
    cmp errors plain
    diff output <(printf '%s\n' "$3") || { echo "$1: the report differs"; exit 1; }
}

# error KIND MESSAGE LOCATION FRAMES
error() {
    printf '{"severity":"error","kind":"%s","message":"%s","location":%s,"macro_expansion":[%s]}' "$@"
}

# at FILE START TEXT: the place of TEXT, which has to be there on disk.
at() {
    local found
    found=$(head -c "$(($2 + ${#3}))" "$1" | tail -c "${#3}")
    [[ $found == "$3" ]] || { echo "$1 has \`$found\` at $2, not \`$3\`" >&2; exit 1; }
    printf '{"file":"%s","start_byte":%d,"end_byte":%d}' "$1" "$2" "$(($2 + ${#3}))"
}

# document COUNT DIAGNOSTIC...
document() {
    local IFS=,
    printf '{"version":1,"error_count":%d,"diagnostics":[%s]}' "$1" "${*:2}"
}

prelude='#[lang = "prelude"] pub mod prelude {}'
wrong_type='expected `u8`, found `bool`'

printf '%s\n' "$prelude" 'fn main() -> u8 { 7 }' > good.rt
reports good.rt 0 "$(document 0)"
[[ -x app.out ]]

printf '%s\n' "$prelude" 'fn f() -> u8 { true }' 'fn g() -> u8 { missing }' > two.rt
reports two.rt 1 "$(document 2 "$(error type "$wrong_type" "$(at two.rt 54 true)" "")" \
    "$(error resolve 'nothing named `missing` is in scope' "$(at two.rt 76 missing)" "")")"

printf '%s\n' "$prelude" 'fn f( {' > syntax.rt
reports syntax.rt 1 "$(document 1 "$(error syntax 'expected a pattern' "$(at syntax.rt 45 '{')" "")")"

# A macro's code has the place of the outermost call, and then where each macro has it.
printf '%s\n' "$prelude" 'macro_rules! inner { () => { true } }' 'macro_rules! outer { () => { inner!() } }' \
    'fn f() -> u8 { outer!() }' > macros.rt
reports macros.rt 1 "$(document 1 "$(error type "$wrong_type" "$(at macros.rt 134 'outer!()')" \
    "$(at macros.rt 68 true),$(at macros.rt 106 'inner!()')")")"

# The compiler skips a byte order mark and a `#!` line, but the places count them.
printf '\xef\xbb\xbf#!/usr/bin/env rattle\n%s\nfn f() -> u8 { true }\n' "$prelude" > script.rs
reports script.rs 1 "$(document 1 "$(error type "$wrong_type" "$(at script.rs 79 true)" "")")"

# A `cfg_attr` of several attributes gives way to a longer text, and the places are still those on disk, on each side of it.
printf '\xef\xbb\xbf%s\nfn a() -> u8 { true }\n' "$prelude" > attributes.rs
printf '%s\n' '#[cfg_attr(unix, inline, must_use)] fn b() -> u8 { true }' '#[cfg(windows)] fn gone() -> u8 { true }' \
    '#[cfg_attr(unix, inline, must_use, cold)] fn c() -> u8 { true }' 'fn d() -> u8 { missing }' >> attributes.rs
places=()
while IFS=: read -r start text; do
    places+=("$(at attributes.rs "$start" "$text")")
done < <(LC_ALL=C grep -aobE 'true|missing' attributes.rs)
[[ ${#places[@]} == 5 ]]
reports attributes.rs 1 "$(document 4 "$(error type "$wrong_type" "${places[0]}" "")" \
    "$(error type "$wrong_type" "${places[1]}" "")" "$(error type "$wrong_type" "${places[3]}" "")" \
    "$(error resolve 'nothing named `missing` is in scope' "${places[4]}" "")")"

# The count is of all errors, and the list has as many as the text.
{ echo "$prelude"; for i in {1..40}; do echo "fn f$i() -> u8 { true }"; done; } > many.rt
build many.rt --diagnostic-format json
[[ $status == 1 && $(wc -l < output) == 1 ]]
grep -q '^{"version":1,"error_count":40,' output
[[ $(grep -o '"severity":"error"' output | wc -l) == "$(grep -c '^error: ' errors)" ]]

# An error of no place in the source.
reports missing.rt 1 \
    "$(document 1 "$(error general "can't read missing.rt: No such file or directory (os error 2)" null "")")"

# refuses MESSAGE STEP ARGUMENT...: it reads no source, and standard output stays empty.
refuses() {
    status=0
    "$rattle" "$2" --crate-name app --output refused "${@:3}" > output 2> errors < /dev/null || status=$?
    [[ $status != 0 && ! -s output && ! -e refused ]] && grep -qF "$1" errors ||
        { echo "$2 should say: $1"; cat output errors; exit 1; }
}
json=(--diagnostic-format json)
for option in --incremental --watch; do
    refuses '`--diagnostic-format json` takes neither `--incremental` nor `--watch`' \
        build --unproved "$option" "${json[@]}" app=good.rt
done
takers='only `build`, `contracts`, `theorem` and `verdict` take `--diagnostic-format json`'
for step in interface contract-list logic; do
    refuses "$takers" "$step" "${json[@]}" good.rt
done
refuses "$takers" object --unproved "${json[@]}" good.rt
refuses 'takes `text` or `json`, and not `xml`' build --unproved --diagnostic-format xml app=good.rt
