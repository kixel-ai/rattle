#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# A trial reports what the theorem step does of the chosen functions, and leaves nothing that a verdict could take.
set -euo pipefail

work=$1
shift
# An interface serves only checks under its own limit, so AnTT's tools get the trial's.
logic=(--logic-hashes "$LOGIC_HASHES" --max-proof-steps 60000000)
while (($#)); do
  logic+=(--logic "$1=$2")
  shift 2
done
mkdir -p "$work"

# step STEP CRATE ARGUMENT...
step() {
  "$RATTLE" "$1" --crate-name "$2" --library-crates low --threads 8 --output "$work/$2.$1" "${@:3}"
}

proving_step() {
  step "$@" "${logic[@]}" --checked-logic "$work/low.logic" --untracked
}

# share CRATE SOURCE DEPENDENCY...
share() {
  local source=("$work/$1.rt") below=() name
  echo "$2" > "$work/$1.rt"
  for name in "${@:3}"; do
    source+=(--interface "$work/$name.interface")
    below+=(--contracts "$work/$name.contracts")
  done
  step interface "$1" "${source[@]}"
  proving_step contracts "$1" "${source[@]}" "${below[@]}"
}

theorem() {
  proving_step theorem app "$work/app.rt" --antt "Lib.antt=$work/Lib.antt" \
    --interface "$work/low.interface" --contracts "$work/low.contracts" \
    --interface "$work/high.interface" --contracts "$work/high.contracts" "$@"
}

# refused MESSAGE COMMAND...
refused() {
  if "${@:2}" 2> "$work/errors" || ! grep -q -- "$1" "$work/errors"; then
    echo "expected an error with: $1"
    cat "$work/errors"
    exit 1
  fi
}

step logic low "${logic[@]}"
share low '#[lang = "prelude"] pub mod prelude {}'
share middle 'pub fn seven() -> u8 ensures { result ≡ 7 } { 7 }' low
share high 'pub fn status() -> u8 ensures { result ≡ 7 } { middle::seven() }' low middle
# Lengths of long appends, since a report says what the steps were spent on from 10,000 on.
lists=$(printf 'x%s ' {1..40})
cat > "$work/Lib.antt" <<EOF
pub from Prim.Native.Nat use ℕ
pub from native.List use length, length-map, lengths as default_tactic
pub from std.List use List, map, [], ◌++◌
from std.Path use ◌≡◌
pub blank : List ℕ
blank = map (λ x. x) []
pub written : (xs : List ℕ) → length (map (λ x. x) xs) ≡ length xs
written xs = length-map _ (λ x. x)
pub reversed : ($lists: List ℕ) → length (${lists// / ++ }[]) ≡ length ($(printf 'x%s ++ ' {40..1})[])
reversed $lists= grind default_tactic
EOF
records=$(printf -- '--records %s ' "$work"/{low,middle,high}.contracts.records)

echo 'fn main() -> u8 ensures { result ≡ 7 } { high::status() } fn other() {}' > "$work/app.rt"
emit="$work/antt"
theorem --trial --emit-antt "$emit" $records
test -f "$emit/antt-project.json"
test -x "$emit/bin/antt"
"$emit/bin/antt" check "$emit"
"$emit/bin/antt" info --json "$emit/proofs/Lib.antt" > "$work/info.json"
python3 - "$work/info.json" <<'PY'
import json, sys
info = json.load(open(sys.argv[1]))
fillings = info["fillings"]
[written] = [it for it in fillings["blanks"] if it["kind"] == "underscore"]
assert written["text"] == "xs", info
assert any(it["insert"] == "xs" and it["offset"] == written["span"][0] for it in fillings["edits"]), info
PY
"$emit/bin/antt" tokens "$emit/proofs/Lib.antt" > "$work/tokens.json"
"$emit/bin/antt" report "$emit/proofs/Lib.antt" > "$work/proof-report.json"
python3 - "$work/proof-report.json" <<'PY'
import json, sys
report = json.load(open(sys.argv[1]))
declarations = report.get("declarations", [])
assert declarations, report
spent = []
for declaration in declarations:
    memory = declaration.get("memory", {})
    assert isinstance(memory.get("elaboration_peak_bytes"), int), declaration
    assert isinstance(memory.get("kernel_peak_bytes"), int), declaration
    steps = declaration.get("steps", {})
    assert isinstance(steps.get("phases"), dict), declaration
    if steps.get("spent") is not None:
        spent.append(steps["spent"])
for each in spent:
    assert all(isinstance(each.get(key), list) for key in ("unfolded", "tactic_calls", "solved_late")), each
assert any(each["tactic_calls"] for each in spent), report
PY
answers=$(find "$emit/generated" -path '*answers*' -type f -name '*.antt' -print -quit)
test -n "$answers"
# Unlike the proofs, the answers rest on interfaces.
"$emit/bin/antt" info "$answers" > "$work/answers-info"
"$emit/bin/antt" tokens "$answers" > "$work/answers-tokens"
"$emit/bin/antt" report "$answers" > "$work/answers-report.json"
python3 - "$work/answers-report.json" <<'PY'
import json, sys
report = json.load(open(sys.argv[1]))
declarations = report.get("declarations", [])
assert declarations, report
for declaration in declarations:
    memory = declaration.get("memory", {})
    assert isinstance(memory.get("elaboration_peak_bytes"), int), declaration
    assert isinstance(memory.get("kernel_peak_bytes"), int), declaration
    assert isinstance(declaration.get("steps", {}).get("phases"), dict), declaration
PY
refused 'already exists' theorem --trial --emit-antt "$emit" $records
# An edit of the author's file reaches the project, with no other trial.
cp "$work/Lib.antt" "$work/Lib.kept"
echo 'broken = missing' >> "$work/Lib.antt"
if "$emit/bin/antt" check "$emit" > "$work/live"; then
  echo "the project didn't see an edit"
  exit 1
fi
cp "$work/Lib.kept" "$work/Lib.antt"
refused 'needs theorem --trial' theorem --emit-antt "$work/rejected"

for options in '' '--only main' "$records" "$records --only main"; do
  theorem
  theorem --trial $options
  [[ ! -e $work/app.theorem ]] || { echo "a theorem stayed after: $options"; exit 1; }
done
refused 'one build' theorem --trial --records "$work/high.contracts.records"
refused 'needs `--trial`' theorem $records
refused 'takes `--trial`' proving_step contracts app "$work/app.rt" --trial

echo 'fn main() -> u8 ensures { result ≡ 8 } { high::status() } fn other() {}' > "$work/app.rt"
refused 'goal returns' theorem
mv "$work/errors" "$work/expected"
for options in '' '--only main' "$records" "$records --only main"; do
  refused 'goal returns' theorem --trial $options
  cmp "$work/errors" "$work/expected"
done

# A trial keeps what a file names, and what the selected functions lead to. Only a trial drops the rest.
echo 'fn main() -> u8 { 7 } fn other() {}' > "$work/app.rt"
sed -i '1i from Rattle.app.crate.src use other' "$work/Lib.antt"
theorem --trial --only main

# An open goal is still an error, and the project shows it to AnTT's own tools.
echo 'fn main() -> u8 ensures { result ≡ 8 } { 7 } fn other() {}' > "$work/app.rt"
refused 'goal returns' theorem --trial --emit-antt "$work/open" $records
if "$work/open/bin/antt" report "$work/open/generated/Rattle-app-crate-answers/Lib.antt" > "$work/open.json"; then
  echo "the report accepts an open goal"
  exit 1
fi
python3 - "$work/open.json" <<'PY'
import json, sys
statuses = {it["name"]: it["status"] for it in json.load(open(sys.argv[1]))["declarations"]}
assert statuses == {"main-returns": "rejected"}, statuses
PY

# Nor does it need a default tactic. The answer that is missing then has no text, which the error says.
cp "$work/Lib.antt" "$work/Lib.kept"
sed -i 's/, lengths as default_tactic//; /^reversed/s/default_tactic/lengths/; s/length-map$/length-map, lengths/' "$work/Lib.antt"
refused "lacks what AnTT couldn't print" theorem --trial --emit-antt "$work/unanswered" $records
grep -q 'main-returns' "$work/errors"
"$work/unanswered/bin/antt" check "$work/unanswered/generated/Rattle-app-crate-goals/Lib.antt"
cp "$work/Lib.kept" "$work/Lib.antt"

echo 'fn helper() -> u8 ensures { result ≡ unknown } { 7 } fn main() -> u8 { helper() } fn other() {}' > "$work/app.rt"
refused 'unknown' theorem --only main
mv "$work/errors" "$work/expected"
refused 'unknown' theorem --trial --only main
cmp "$work/errors" "$work/expected"
refused 'unknown' theorem --only other
theorem --trial --only other

# Unless it is told to leave them, a trial also proves what the chosen functions call.
echo 'fn helper() -> u8 ensures { result ≡ 8 } { 7 } fn main() -> u8 { helper() } fn other() {}' > "$work/app.rt"
refused 'goal returns' theorem --trial --only main
theorem --trial --only main --no-callees
refused 'goal returns' theorem --trial --only helper --no-callees
refused 'needs `--trial` and `--only`' theorem --only main --no-callees
refused 'needs `--trial` and `--only`' theorem --trial --no-callees
refused 'needs `--contracts`' proving_step theorem low "$work/low.rt" --trial $records
