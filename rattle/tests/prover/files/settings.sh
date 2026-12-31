#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Even a build that tracks its own sources can't mix files that were made with other settings.
source "$(dirname "$0")/../steps.sh"
library=lib

proving_step() {
  step "$@" "${logic[@]}" --checked-logic "$work/lib.logic" $(unhashed "$1")
}

# refused MESSAGE COMMAND...
refused() {
  if ! fails "${@:2}" || ! grep -qF -- "$1" "$work/errors"; then
    echo "expected the refusal: $1, from ${*:2}"
    cat "$work/errors"
    exit 1
  fi
}

# The logic's folder keeps the axioms and the step limit that it was checked with.
step logic lib "${logic[@]}"
for changed in '--axiom Prim.Axiom.lem' '--max-proof-steps 60000000'; do
  refused 'made from other files or options' step logic lib "${logic[@]}" $changed
done

echo 'pub from native.List use lengths as default_tactic' > "$work/Lib.antt"
tactic=(--antt "Lib.antt=$work/Lib.antt")

# share STATUS
share() {
  echo "#[lang = \"prelude\"] pub mod prelude {} #[lang = \"option\"] pub enum Option<T> { None, Some(T) }
pub struct Status { pub it: $1 }" > "$work/lib.rt"
  step interface lib "$work/lib.rt"
  step codegen-interface lib "$work/lib.rt"
  proving_step contracts lib "$work/lib.rt"
}

contracts=(--contracts "$work/lib.contracts")
below=(--interface "$work/lib.interface" "${contracts[@]}")
program() {
  proving_step theorem app "$work/app.rt" "${below[@]}" "${tactic[@]}" "$@"
}

echo 'fn main() -> u8 { 7 }' > "$work/app.rt"
share u16
mkdir "$work/other"
cp "$work/lib.contracts.layouts" "$work/other"
share u8
proving_step theorem lib "$work/lib.rt" "${contracts[@]}" --sliced "${tactic[@]}"
program

# Every setting of proving is checked, whether it is recorded or given.
refused 'made from other files or options' step logic lib "${logic[@]}" --axiom Prim.Axiom.ac
for changed in '--axiom Prim.Axiom.lem' '--checked-axioms Prim.Axiom.lem' '--max-proof-steps 60000000'; do
  refused 'run the logic step again, or name its axioms by `--checked-axioms`' program $changed
done
refused '`--only` needs `--trial`' program --only main
[[ ! -e $work/app.theorem ]]
refused 'an option names `lob`' program --feature lob/fast
refused 'names `app`' program --test-crate app
refused 'names `lob`' program --test-crate lob
refused 'made with another' program --test-crate lib

# A file from beside another build's contracts is refused, even though no source is hashed.
typing() {
  proving_step typing lib "${contracts[@]}" "$work/lib.theorem"
}
typing

cp "$work/lib.contracts.layouts" "$work/kept"
cp "$work/other/lib.contracts.layouts" "$work/lib.contracts.layouts"
refused "wasn't made with" typing
cp "$work/kept" "$work/lib.contracts.layouts"

# The records name their crate.
echo 'pub struct Other;' > "$work/low.rt"
step interface low "$work/low.rt" --interface "$work/lib.interface"
proving_step contracts low "$work/low.rt" "${below[@]}"
cp "$work/lib.contracts.records" "$work/kept"
cp "$work/low.contracts.records" "$work/lib.contracts.records"
refused damaged proving_step theorem lib "$work/lib.rt" "${contracts[@]}" --sliced "${tactic[@]}"
cp "$work/kept" "$work/lib.contracts.records"
proving_step theorem lib "$work/lib.rt" "${contracts[@]}" --sliced "${tactic[@]}"

# A verdict takes only its own options, and says which settings the program has.
program
verdict() {
  proving_step verdict app "$work"/{lib,app}.theorem "$@"
}
refused "doesn't take \`--unproved-module\`" verdict --unproved-module rest
for option in -O3 '--stack-size 65536' '--fuel 1' --notes --baseline; do
  refused "doesn't take" verdict --mir $option
done
refused 'an option names `lob`' verdict --env lob/MODE=1
program --feature app/fast
refused 'made with another' verdict
verdict --feature app/fast 2> "$work/notes"
grep -qF 'this verdict uses `app` with --feature fast' "$work/notes"

# A conditional verdict needs an exact path or a whole module for each import, and a use for each path. No function can
# pass for a module, since no body may declare an import.
echo 'fn abs() { unsafe extern "C" { safe fn htonl(x: u32) -> u32; } let _any = htonl(1); } fn main() {}' > "$work/app.rt"
refused "so a body can't declare one" program
echo 'mod abs { unsafe extern "C" { pub safe fn htonl(x: u32) -> u32; } }
unsafe extern "C" { safe fn ntohl(x: u32) -> u32; }
fn main() -> u8 { let _any = abs::htonl(1); let _other = ntohl(1); 7 }' > "$work/app.rt"
program
foreign() {
  local options=() path
  for path in "$@"; do options+=(--axiom "$path"); done
  verdict --image "$work/missing" "${options[@]}"
}
refused 'missing' foreign 'app::*'
refused 'missing' foreign 'app::abs::*' app::ntohl
refused 'missing' foreign app::abs::htonl app::ntohl
refused 'no `--axiom` allows that' foreign app
refused 'no `--axiom` allows that' foreign 'app::abs::*' 'app::ntohl::*'
refused "\`--axiom app::ntohl::*\` doesn't match" foreign 'app::*' 'app::ntohl::*'
refused "\`--axiom app::gone\` doesn't match" foreign 'app::*' app::gone
refused 'duplicate `--axiom' foreign 'app::*' 'app::*'
refused 'control character' foreign $'app::*\n'
