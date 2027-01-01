#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Checks `--diagnostic-format json` on the proving steps: each report has the kind and the place of what is wrong, and
# the text and the exit status are as without it. Then it checks what the `typing` step says of missing contracts.
source "$(dirname "$0")/steps.sh"
library=low,app

# It runs in the folder, so that the reports name each file alone. Bazel's paths are relative.
RATTLE=$(realpath -s "$RATTLE")
logic=(--logic-hashes "$(realpath -s "$LOGIC_HASHES")")
for it in "${libraries[@]}"; do
  [[ $it == --logic ]] || logic+=(--logic "${it%%=*}=$(realpath -s "${it#*=}")")
done
cd "$work"
work=.

prelude='#[lang = "prelude"] pub mod prelude {} '
printf '%s\n' 'from RattleGenerated.Prelude use ThisTarget' 'mod proofs {𝓁} ⦃this_target : ThisTarget⦄ where' \
  'pub from native.List use lengths as default_tactic' > Proofs.antt

step logic low "${logic[@]}"
logic+=(--checked-logic low.logic)

fail() {
  echo "$1"
  cat output errors
  exit 1
}

# reports STATUS STEP CRATE ARGUMENT...: runs the step without the option and with it. The report goes to `output`.
reports() {
  local expected=$1 status
  shift
  for format in text json; do
    status=0
    step "$1" "$2" "${logic[@]}" --diagnostic-format $format "${@:3}" > output 2> errors || status=$?
    [[ $status == "$expected" ]] || fail "$1 with $format: exit status $status"
    if [[ $format == text ]]; then
      [[ ! -s output ]] || fail "$1 wrote to standard output"
      mv errors plain
    fi
  done
  cmp plain errors || fail "$1: the option changed the text"
  [[ $(wc -l < output) == 1 ]] || fail "$1: the report isn't one line"
}

# has TEXT...: the report has each.
has() {
  local text
  for text; do
    grep -qF -- "$text" output || fail "expected in the report: $text"
  done
}

# at FILE TEXT: the place of the first TEXT in it, in bytes.
at() {
  local start
  start=$(grep -obF -- "$2" "$1" | sed -n '1s/:.*//p')
  printf '{"file":"%s","start_byte":%d,"end_byte":%d}' "$1" "$start" "$((start + $(printf %s "$2" | wc -c)))"
}

clean='{"version":1,"error_count":0,"diagnostics":[]}'
low=(--contracts low.contracts --antt Lib.antt=Proofs.antt low.rt)

# An error of the compiler's.
echo "$prelude fn f(a: Nope) -> u8 { a }" > low.rt
reports 1 contracts low low.rt
has '"error_count":1,' '"kind":"resolve","message":"nothing named `Nope` is in scope"' "\"location\":$(at low.rt Nope),"

# A clause that antt refuses.
echo "$prelude fn f(a: u8) -> u8 ensures { nope } { a }" > low.rt
reports 0 contracts low low.rt
has "$clean"
reports 1 theorem low "${low[@]}"
has '"kind":"antt","message":"`nope` is not in scope' "\"location\":$(at low.rt nope),"

# A goal that is false, also in a macro's code.
echo "$prelude fn f(a: u8) -> u8 ensures { result ≡ 3 } { a }" > low.rt
reports 0 contracts low low.rt
reports 1 theorem low "${low[@]}"
start=$(at low.rt 'fn f' | grep -oP '(?<="start_byte":)\d+')
has '"kind":"goal","message":"`f` has goals that its tactic doesn'"'"'t prove\n' '⟦result ≡ 3⟧' \
  "\"location\":{\"file\":\"low.rt\",\"start_byte\":$start,\"end_byte\":$start},\"macro_expansion\":[]"

echo "$prelude macro_rules! make { () => { fn f(a: u8) -> u8 ensures { result ≡ 3 } { a } } } make!();" > low.rt
reports 0 contracts low low.rt
reports 1 theorem low "${low[@]}"
start=$(at low.rt 'fn f' | grep -oP '(?<="start_byte":)\d+')
has '"kind":"goal"' "\"location\":$(at low.rt 'make!();')," \
  "\"macro_expansion\":[{\"file\":\"low.rt\",\"start_byte\":$start,\"end_byte\":$start}]"

# An error with no place.
echo "$prelude fn f(a: u8) -> u8 ensures { result ≡ 4 } { a }" > low.rt
reports 1 theorem low "${low[@]}"
has '"kind":"general","message":"low.contracts is out of date' '"location":null'

# The warnings of a theorem that is proved. It has no errors, and is the same theorem.
echo "$prelude pub fn f() -> u8 ensures { result < 256 } ensures one { result ≡ 1 } { 1 }" > low.rt
reports 0 contracts low low.rt
reports 0 theorem low "${low[@]}"
has "$clean"
cp low.theorem plain.theorem
reports 0 theorem low "${low[@]}" --weak-contracts
has '"error_count":0,' '"severity":"warning","kind":"weak-contract"' "\"location\":$(at low.rt ' result < 256 '),"
[[ $(grep -o '"severity"' output | wc -l) == 1 ]] || fail "expected one warning"
cmp plain.theorem low.theorem

for arguments in "contracts low low.rt" "theorem low --trial ${low[*]}"; do
  ! step $arguments "${logic[@]}" --weak-contracts 2> errors || fail "--weak-contracts should be refused: $arguments"
  grep -q 'error: .*`--weak-contracts`' errors || fail "no usage error: $arguments"
done

# A crate above it, whose check needs the contracts of the one below.
echo 'fn main() -> u8 ensures { result ≡ 1 } { low::f() }' > app.rt
step interface low low.rt
step typing low "${logic[@]}" low.theorem
app=(--interface low.interface --contracts low.contracts app.rt)
reports 0 contracts app "${app[@]}"
reports 1 theorem app --interface low.interface --contracts app.contracts app.rt
has '"kind":"statement","message":"no contracts have `low::f`'
reports 0 theorem app "${app[@]}" --contracts app.contracts --antt Lib.antt=Proofs.antt

fails step typing app "${logic[@]}" app.theorem || fail "the check should need the contracts of low"
grep -A1 'the MIR of `app` fails its type check' errors | grep 'each crate below it has its `--contracts`' ||
  fail "the first advice should be about the contracts"
! grep -q 'split a large function' errors || fail "the size of a function isn't at fault"
step typing app "${logic[@]}" --contracts low.contracts app.theorem

reports 1 verdict app --fuel 0 app.typing
has '"severity":"error"' '"location":null'
reports 0 verdict app --fuel 0 low.typing app.typing
has "$clean"
