#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Both exports start with the same theorem. Decode and run the actual files.
source "$(dirname "$0")/steps.sh"
library=core,app

prove() {
  step "$@" "${logic[@]}" --checked-logic "$work/core.logic"
}

step logic core "${logic[@]}"
cat > "$work/app.rt" <<'END'
#[lang = "prelude"] pub mod prelude {}
#[lang = "unsafe_cell"] pub struct UnsafeCell<T>(T);
pub fn cell(_p: &mut UnsafeCell<u8>) {}
pub fn write(x: &mut u8, v: u8) { *x = v; }
pub fn two(x: &mut u8, y: &mut u8) { *x = *y; }
// Same signature and effects, but callers can ask for separate proof rows.
// Even an uninhabited alternative must disable entry evidence.
pub fn rows(x: &mut u8, y: &mut u8)
    spec rows { λ _ row. ¬ (row ≡ row) }
{
    *x = *y;
}
// Reads through shared integers and arrays leave the unique parameter's flag alone.
pub fn mixed(x: &mut u8, y: &u8) { *x = *y; }
pub fn picked(x: &mut u8, y: &[u8; 2]) { *x = y[1]; }
// The second read is through a pointer that no evidence describes.
pub fn indirect(x: &mut u8, y: &&u8) { *x = **y; }
pub fn raw(_p: *mut u8) {}
pub fn shared(_p: &u8) {}
pub fn pinned(_p: &pin mut u8) {}
pub fn empty(_p: &mut ()) {}
pub fn empty_array(_p: &mut [u32; 0]) {}
pub unsafe fn foreign(_p: &mut u8) {}
pub fn forwards(p: &mut u8) { write(p, 5); }

pub fn array() -> u8 {
    let mut bytes = [7u8, 5u8];
    write(&mut bytes[1], 9);
    bytes[1]
}

pub fn nested() -> u8 {
    let mut a = [1u8, 2u8];
    let mut b = [3u8, 4u8];
    two(&mut a[1], &mut b[0]);
    a[1]
}

struct Pair { a: u8, b: u8 }

fn main() -> u8 {
    let mut pair = Pair { a: 7, b: 9 };
    write(&mut pair.b, pair.a);
    let Pair { a: _, b } = pair;
    b
}
END
cat > "$work/Lib.antt" <<'END'
from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where
use Rattle.app.crate.goals as goals
from RattleAssertions.Assertion use Resources
from RattleOwnership.Setting use Setting, the_base
from std.Path use refl
mod _ {𝓁} ⦃R : Resources {𝓁}⦄ ⦃S : Setting {𝓁}⦄ where
  pub rows-rows-by_hand : goals.rows-rows {𝓁}
  rows-rows-by_hand _ _ _ _ _ _ _ never = absurd (never refl)
END
prove theorem app --antt "Lib.antt=$work/Lib.antt" "$work/app.rt"
mv "$work/app.theorem" "$work/original"
prove theorem app --antt "Lib.antt=$work/Lib.antt" --mir-metadata "$work/app.evidence" "$work/app.rt"
cmp "$work/original" "$work/app.theorem"
export_mir() {
  prove verdict app --mir "$work/app.theorem" "$@"
}

# A default export must leave unrelated files alone.
echo keep > "$work/app.verdict.meta"
export_mir
grep -qx keep "$work/app.verdict.meta"
mv "$work/app.verdict" "$work/default"

# Without contract evidence, even a leaf taking a non-null pointer gets no alias flag.
export_mir --mir-metadata "$work/untyped"
if grep -q '^noalias ' "$work/untyped"; then exit 1; fi
cmp "$work/default" "$work/app.verdict"

# Item IDs from base::ItemId::root("app").child(name).
two=388068629915156854
nested=693972129055859419
write=15299194442446258557
main=12930405624297993497
array=1263038783174122615
forwards=14584622310019862112
mixed=6372016041000413865
picked=6213631210272652678
for mode in plain scalar; do
  options=()
  if [[ $mode == scalar ]]; then options+=(--mir-opt=scalarize); fi
  meta="$work/$mode.meta"
  export_mir --mir-metadata "$meta" --mir-evidence "$work/app.evidence" "${options[@]}"
  mv "$work/app.verdict" "$work/$mode.mir"
  checksum=$(tail -c8 "$work/$mode.mir" | od --endian=big -An -tu8 | tr -d ' ')
  test "$(head -n1 "$meta")" = "rattle-mir-metadata 1 $checksum"
  test "$(tail -n1 "$meta")" = end
  # The two byte loans are separate by contract. Inlining adds a confined leaf.
  # A shared parameter never gets the flag itself.
  expected=("noalias $write 0" "noalias $two 0" "noalias $two 1" "noalias $mixed 0")
  if [[ $mode == scalar ]]; then expected+=("noalias $forwards 0" "noalias $picked 0"); fi
  diff -u <(printf '%s\n' "${expected[@]}" | sort) <(grep '^noalias ' "$meta" | sort)
  step interpret app --mir "$work/$mode.mir"
  grep -qx 'returned 7' "$work/app.interpret"
  mv "$work/app.interpret" "$work/$mode.result"
done
cmp "$work/default" "$work/plain.mir"
if cmp -s "$work/plain.mir" "$work/scalar.mir"; then exit 1; fi
cmp "$work/plain.result" "$work/scalar.result"
# The borrow and read are stack projections. Scalarization removes the allocation.
grep -Eq "^inbounds $main [0-9]+$" "$work/plain.meta"
grep -Eq "^inbounds $array [0-9]+$" "$work/plain.meta"
if grep -q '^inbounds ' "$work/scalar.meta"; then exit 1; fi

# The two indexed borrows are of the outer and inner allocations, respectively.
grep -qx "inbounds $nested 7" "$work/plain.meta"
grep -qx "inbounds $nested 10" "$work/plain.meta"

# Evidence is tied to the actual checked interface. A stale file must fail closed.
echo 'fn main() -> u8 { 4 }' > "$work/other.rt"
prove theorem app "$work/other.rt"
fails export_mir --mir-metadata "$work/plain.meta" --mir-evidence "$work/app.evidence"
grep -q 'no matching theorem' "$work/errors"
test ! -e "$work/plain.meta"
test ! -e "$work/app.verdict"
fails export_mir --mir-evidence "$work/app.evidence"
fails prove theorem app --mir-metadata "$work/app.theorem" "$work/app.rt"
fails prove theorem app --trial --mir-metadata "$work/app.evidence" "$work/app.rt"

fails prove verdict app --mir-opt scalarize "$work/app.theorem"
fails export_mir --mir-opt other
fails export_mir --mir-opt scalarize --axiom app::read
grep -q "don't support a verdict with" "$work/errors"
fails export_mir --mir-metadata "$work/refused" --axiom app::read
grep -q "don't support a verdict with" "$work/errors"
fails export_mir --mir-opt scalarize --mir-opt scalarize
fails export_mir --mir-metadata "$work/app.verdict"
fails export_mir --mir-metadata "$work/app.theorem"
fails step interpret app --mir "$work/app.theorem"

# An unsafe caller trying to lend the same raw pointer twice still needs a proof.
cat > "$work/alias.rt" <<'END'
pub fn two(x: &mut u8, y: &mut u8) { *x = *y; }
pub unsafe fn alias(p: *mut u8) {
    unsafe { two(&mut *p, &mut *p); }
}
fn main() -> u8 { 0 }
END
fails prove theorem app "$work/alias.rt"
grep -q 'this makes or follows a raw pointer' "$work/errors"
test ! -e "$work/app.theorem"
