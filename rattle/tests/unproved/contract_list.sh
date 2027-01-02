#!/bin/bash
# Copyright 2026 Open Rattle contributors
# SPDX-License-Identifier: Apache-2.0

# Checks `rattle contract-list` on a crate that has a function of every shape: its list is
# `contract_list/expected.jsonl`, line by line. Then what the list has to do beside that: its places cut out the text
# that they are of, it needs no right body, spec or proof, it follows a type to its real name, and it says what only
# the test build has.
set -euo pipefail

rattle=$(realpath -s "$RATTLE")
here=$(realpath -s "$(dirname "$0")")
library=$here/../../library
rm -rf "$1/contract_list"
mkdir -p "$1/contract_list/below"
cd "$1/contract_list"

crates=(core global os access heap alloc std)
list=$(IFS=,; echo "${crates[*]}")
declare -A below=([core]="" [global]="core" [os]="core" [access]="core os" [heap]="core access os" [alloc]="core global" \
    [std]="core access alloc global heap os")
all=()
for crate in "${crates[@]}"; do
    all+=(--interface "../below/$crate.interface" --codegen-interface "../below/$crate.codegen-interface")
done

# Both interfaces of each crate, with the crates that need only earlier ones side by side.
for together in core "global os" "access alloc" heap std; do
    running=()
    for crate in $together; do
        options=()
        for dependency in ${below[$crate]}; do
            options+=(--interface "below/$dependency.interface" --codegen-interface "below/$dependency.codegen-interface")
        done
        for step in interface codegen-interface; do
            "$rattle" $step --library-crates "$list" --crate-name "$crate" --output "below/$crate.$step" \
                "${options[@]}" "$library/$crate/src/lib.rt" &
            running+=($!)
        done
    done
    for process in "${running[@]}"; do
        wait "$process"
    done
done

# contracts FOLDER OUTPUT [OPTION...]. It runs in the folder, so that the files have the same names in each.
contracts() {
    (cd "$1" && timeout 60 "$rattle" contract-list --library-crates "$list" --crate-name one_of_each --output "../$2" \
        "${@:3}" "${all[@]}" src/lib.rt)
}

fail() {
    echo "$1"
    exit 1
}

# cut_out FILE START END. The last command reads all that it is given, so the first never writes to a closed pipe.
cut_out() {
    head -c "$3" "$1" | tail -c "$(($3 - $2))"
}

# copy FOLDER: the crate again, for a change.
copy() {
    cp -rL "$here/contract_list" "$1"
    chmod -R u+w "$1"
}

copy whole
contracts whole list.jsonl
diff "$here/contract_list/expected.jsonl" list.jsonl > difference || {
    cut -c1-400 difference
    fail "the list differs from contract_list/expected.jsonl; if that is meant, copy $PWD/list.jsonl over it"
}

# Every place of a clause starts at its keyword and ends after its brace, or is a macro's call.
count=0
while read -r kind file start end; do
    text=$(cut_out "whole/$file" "$start" "$end")
    [[ $text == "$kind"*"}" || $text == "limited!("*");" ]] || fail "a clause of $file isn't at $start: $text"
    count=$((count + 1))
done < <(grep -oP '"kind":"[a-z_]+","name":.*?"inherited":(true|false),"at":\{[^}]*\}' list.jsonl |
    sed -E 's/^"kind":"([a-z_]+)".*"file":"([^"]*)".*"byte_start":([0-9]+),"byte_end":([0-9]+)\}$/\1 \2 \3 \4/')
[[ $count -gt 30 ]] || fail "only $count clauses have a place"

# A body that doesn't type check, a contract that is false and specs that are gone change nothing but places after them.
copy broken
rm -r broken/specs
echo 'fn wrong() -> u32 { true }' >> broken/src/marks.rt
contracts broken broken.jsonl
diff <(grep -v '::wrong"\|contracts-finished' broken.jsonl) <(grep -v contracts-finished list.jsonl) ||
    fail "a wrong body or missing specs changed the list"
grep -q '"path":"one_of_each::marks::wrong"' broken.jsonl

# A `cfg_attr` of several attributes gives way to a longer text, and the places after it are still those on disk.
copy longer
{
    echo '#[cfg_attr(unix, inline, must_use)] fn before() -> u32 { 71 }'
    echo 'fn after() -> u32 { 72 }'
} >> longer/src/dialect.rs
contracts longer longer.jsonl
for expected in 'before { 71 }' 'after { 72 }'; do
    record=$(grep "\"path\":\"[^\"]*::${expected%% *}\"" longer.jsonl)
    read -r line column start end < <(sed -E 's/.*"body":\{"file":"src\/dialect.rs","line":([0-9]+),"column":([0-9]+),.*/\1 \2 &/
        s/^([0-9]+ [0-9]+) .*"body":\{[^}]*"byte_start":([0-9]+),"byte_end":([0-9]+)\}.*/\1 \2 \3/' <<< "$record")
    text=$(cut_out longer/src/dialect.rs "$start" "$end")
    [[ $text == "${expected#* }" ]] || fail "the body of \`${expected%% *}\` isn't at $start: $text"
    [[ $(sed -n "${line}p" longer/src/dialect.rs | cut -c"$column-") == "$text" ]] ||
        fail "the body of \`${expected%% *}\` isn't at line $line, column $column"
done

# A header that names nothing is an error, and leaves no list.
echo 'fn worse(it: Missing) {}' >> broken/src/marks.rt
! contracts broken broken.jsonl 2> errors || fail "a header with an unknown type should be refused"
grep -q 'nothing named `Missing`' errors
[[ ! -e broken.jsonl ]]

# The compiler decides what a name means.
copy renamed
sed -i 's/^type u8 = u64;/type u8 = u16;/' renamed/src/lib.rt
contracts renamed renamed.jsonl
grep -q '"written":"u8","resolved":"u64"' list.jsonl
grep -q '"written":"u8","resolved":"u16"' renamed.jsonl
! grep -q '"resolved":"[^"]*u64' renamed.jsonl || fail "the old meaning of \`u8\` is still in the list"

# With its tests, the list has two functions more, and says that only the tests have them.
contracts whole tests.jsonl --tests
! grep -q '"test_only":true' list.jsonl
diff <(grep '"reason":"function"' tests.jsonl | grep -v '"test_only":true') <(grep '"reason":"function"' list.jsonl)
[[ $(grep '"test_only":true' tests.jsonl | grep -o '"path":"[^"]*"' | tr '\n' ' ') == \
    '"path":"one_of_each::tests::helper" "path":"one_of_each::tests::midpoint_of_equal" ' ]]
