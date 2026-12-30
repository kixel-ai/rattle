#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0

set -euo pipefail
formatter=$PWD/$1
cd "$TEST_TMPDIR"

printf 'fn f() {}\n' > clean.rt
printf 'fn  f(){}' > original
cp original first.rt
cp original second.rt

reject() {
    if "$formatter" "$@" >out 2>err; then
        echo "unexpected success: $*" >&2
        exit 1
    fi
    test ! -s out
}

"$formatter" --check clean.rt >out 2>err
test ! -s out
test ! -s err
reject --check first.rt clean.rt second.rt
printf 'error: first.rt: needs formatting\nerror: second.rt: needs formatting\n' > expected
cmp expected err
cmp original first.rt
cmp original second.rt

for input in first.rt clean.rt; do
    "$formatter" --stdout "$input" >out
    cmp clean.rt out
done
cmp original first.rt

cp -- original --check
"$formatter" --stdout -- --check >out
cmp clean.rt out
reject --check -- --check
grep -Fx 'error: --check: needs formatting' err
"$formatter" -- --check
cmp -- clean.rt --check

usage() {
    reject "$@"
    grep -q 'usage: rattle_format' err
}
usage
usage --check
usage --
usage --stdout
usage --stdout first.rt second.rt
usage --stdout --check first.rt
usage --check --check first.rt
usage --unknown first.rt
usage -x first.rt
usage first.rt --unknown
cmp original first.rt

printf 'fn {' > broken.rt
reject --stdout broken.rt
grep -F 'broken.rt: line 1: syntax error' err
"$formatter" first.rt second.rt
cmp clean.rt first.rt
cmp clean.rt second.rt
