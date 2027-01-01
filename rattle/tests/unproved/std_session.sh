#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Checks that a session links programs with the whole of std, which can start processes though our runtime
# can't. No build links a program that reaches one of those calls.
set -euo pipefail

rattle=$(realpath -s "$RATTLE")
library=$(realpath -s "$(dirname "$0")/../../library")
mkdir -p "$1"
cd "$1"

crates=(core os access global alloc heap std)
built=()
for crate in "${crates[@]}"; do built+=("$crate=$library/$crate/$crate.rti"); done
names=$(IFS=,; echo "${crates[*]}")

# build OPTION..
build() {
    rm -f app
    "$rattle" build --unproved --library-crates "$names" --crate-name app --output app "$@" \
        "${built[@]}" "app=app.rt,$names" 2> errors > /dev/null < /dev/null
}

# gives STATUS
gives() {
    local status=0
    ./app || status=$?
    [[ $status == "$1" ]] || { echo "expected $1, and found $status"; exit 1; }
}

echo 'fn main() -> u8 { 7 }' > app.rt
for level in "" --baseline; do
    build --incremental $level || { cat errors; exit 1; }
    gives 7
done

cat > app.rt <<'END'
#[partial]
#[unconfined]
fn main() -> u8 {
    match std::process::Command::new("/bin/sh").status() { Ok(_) => 1, Err(_) => 2 }
}
END
for session in "" --incremental "--incremental --baseline"; do
    if build $session; then
        echo "build $session linked a program that starts processes"
        exit 1
    fi
    grep -qF "can't be compiled: the backend has no code for a part of it yet" errors || { cat errors; exit 1; }
    [[ ! -e app ]]
done
