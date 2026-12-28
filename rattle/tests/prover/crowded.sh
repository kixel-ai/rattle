#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# A crate's largest check grows about in line with its functions. So all of this one passes under a tenth of
# antt's usual step limit, which it would exceed if a check grew with their square.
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
} > "$work/app.rt"
echo 'from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where
pub from native.List use lengths as default_tactic' > "$work/Lib.antt"
proving_step $steps contracts app "${below[@]}" "$work/app.rt"
proving_step $steps theorem app "${below[@]}" --contracts "$work/app.contracts" \
  --antt "Lib.antt=$work/Lib.antt" "$work/app.rt"
proving_step $steps typing app "${below[@]}" "$work/app.theorem"

# antt reuses nothing that was made under another limit.
echo 'pub fn same(x: u8) -> u8 { x }' > "$work/small.rt"
small=("${below[@]}" "$work/small.rt")
proving_step $steps contracts small "${small[@]}"
told "under other limits" proving_step $((steps * 2)) theorem small "${small[@]}" --contracts "$work/small.contracts"
proving_step $steps theorem small "${small[@]}" --contracts "$work/small.contracts"

told "step limit" proving_step 1 contracts small "${small[@]}"
for count in 0 10000000000000001; do
  told "has to be from 1 to" proving_step $count contracts small "${small[@]}"
done
