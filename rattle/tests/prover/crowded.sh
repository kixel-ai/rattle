#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# A program's largest check grows about in line with its functions. So all of these pass under a tenth of
# antt's usual step limit, which some would exceed if they grew with their square.
source "$(dirname "$0")/steps.sh"
library=lib
functions=6000
steps=5000000

# proving_step STEPS STEP CRATE ARGUMENT...
proving_step() {
  step "${@:2}" "${logic[@]}" --checked-logic "$work/lib.logic" --max-proof-steps "$1"
}

# told WORDS COMMAND...: it fails, and says so.
told() {
  if ! fails "${@:2}" || ! grep -qF -- "$1" "$work/errors"; then
    echo "expected an error with: $1"
    cat "$work/errors"
    exit 1
  fi
}

echo '#[lang = "prelude"] pub mod prelude { pub use crate::Copy; }
  #[lang = "copy"] pub trait Copy {}' > "$work/lib.rt"
step logic lib "${logic[@]}" --max-proof-steps $steps
step interface lib "$work/lib.rt"
proving_step $steps contracts lib "$work/lib.rt"

below=(--interface "$work/lib.interface" --contracts "$work/lib.contracts")
{
  echo 'pub fn f0(x: u8) -> u8 ensures { result ≡ x } { x }'
  for ((i = 1; i < functions; i++)); do
    echo "pub fn f$i(x: u8) -> u8 ensures { result ≡ x } { f$((i / 2))(x) }"
  done
  echo "fn main() -> u8 { f$((functions - 1))(0) }"
} > "$work/app.rt"
echo 'from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where
pub from native.List use lengths as default_tactic' > "$work/Lib.antt"
proving_step $steps contracts app "${below[@]}" "$work/app.rt"
proving_step $steps theorem app "${below[@]}" --contracts "$work/app.contracts" \
  --antt "Lib.antt=$work/Lib.antt" "$work/app.rt"
proving_step $steps typing app --contracts "$work/lib.contracts" "$work/app.theorem"

# verdict CRATE THEOREM...: links that program, whose note names the limit.
verdict() {
  proving_step $steps verdict "$1" "${@:2}" 2> "$work/notes" || { cat "$work/notes"; exit 1; }
  grep -qF -- "--max-proof-steps $steps" "$work/notes"
}

proving_step $steps theorem lib --contracts "$work/lib.contracts" "$work/lib.rt"
verdict app "$work/lib.theorem" "$work/app.theorem"

# A program's link looks up each function of machine code among all of them.
routines=3200
{
  for ((i = 0; i < routines; i++)); do
    echo "#[total] asm fn r$i(_x: u64) for \"x86-64-v3\" { specs.body } {}"
  done
  for ((i = 0; i < routines; i += 50)); do
    echo "fn g$i() { $(printf 'r%s(0); ' $(seq $i $((i + 49)))) }"
  done
  echo "fn main() -> u8 { $(printf 'g%s(); ' $(seq 0 50 $((routines - 1)))) 0 }"
} > "$work/machine.rt"
echo 'from RattleAssembly.Body use Body
from RattleAssembly.Notation use mov, rax, rdi, reg, ret
from std.List use [], ◌∷◌

abbrev pub body : Body
body = record { code = [ mov rax (reg rdi), ret ]; Claims = Unit }' > "$work/MachineSpecs.antt"
{
  echo 'from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where
use Rattle.machine.crate.assembly as assembly
from RattleAssembly.Machine use performs, returns
from std.Path use refl'
  for ((i = 0; i < routines; i++)); do
    echo "
pub r$i-asm-by_hand {𝓁} : assembly.r$i {𝓁}
r$i-asm-by_hand _ _ _ _ = record {
  result = tt;
  left = tt;
  is_valid = (tt, tt);
  is_allowed = tt;
  is_only = λ _ _ _ _. (refl, refl);
  computes = record {
    floats_fit = omega;
    runs = λ _ _. performs _ _ (refl, refl) (returns (refl, tt, tt));
  };
}"
  done
} > "$work/MachineProofs.antt"
proving_step $steps contracts machine --antt "Lib.antt=$work/MachineSpecs.antt" "$work/machine.rt"
proving_step $steps theorem machine --contracts "$work/machine.contracts" \
  --antt "Lib.antt=$work/MachineProofs.antt" "$work/machine.rt"
verdict machine "$work/machine.theorem"

# antt reuses nothing that was made under another limit.
echo 'pub fn same(x: u8) -> u8 { x }' > "$work/small.rt"
small=("${below[@]}" "$work/small.rt")
proving_step $steps contracts small "${small[@]}"
told "run the logic step again" proving_step $((steps * 2)) theorem small "${small[@]}" --contracts "$work/small.contracts"
unchecked() {
  step "${@:2}" "${logic[@]}" --max-proof-steps "$1"
}
told "under other limits" unchecked $((steps * 2)) theorem small "${small[@]}" --contracts "$work/small.contracts"
proving_step $steps theorem small "${small[@]}" --contracts "$work/small.contracts"

told "step limit" unchecked 1 contracts small "${small[@]}"
for count in 0 10000000000000001; do
  told "has to be from 1 to" proving_step $count contracts small "${small[@]}"
done
