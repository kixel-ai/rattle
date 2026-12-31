#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Exercise both producers against the actual verified compiler.
source "$(dirname "$0")/steps.sh"
verified=compiler/cli/verified/verified
library=app
step logic app "${logic[@]}"
logic+=(--checked-logic "$work/app.logic")

reject() {
  local reason=$1 input=$2
  shift 2
  if ! fails "$verified" compile "$@" < "$input" > "$work/code" ||
      [[ -s $work/code ]] || ! grep -qF -- "$reason" "$work/errors"; then
    echo "expected verified compile to refuse $input with $reason" >&2
    cat "$work/errors" >&2
    exit 1
  fi
}

echo 'fn main() -> u8 { 7 }' > "$work/main.rt"
tar -C "$work" --format=ustar -cf "$work/sources" main.rt
status=0
"$verified" mir app=main.rt < "$work/sources" > "$work/raw" 2> "$work/errors" || status=$?
[[ $status == 2 && ! -s $work/raw ]]
grep -qF 'verified mir --unproved' "$work/errors"
"$verified" mir --unproved app=main.rt < "$work/sources" > "$work/raw"
head -n1 "$work/raw" | grep -Ex 'rattle [0-9a-f]{16} unproved-mir'
reject 'requires `--unproved`' "$work/raw"
"$verified" compile --unproved --baseline < "$work/raw" > "$work/code"
[[ -s $work/code ]]

# The verdict's options have to match the theorem's, and the file carries them.
options=(--feature app/green --env app/SAMPLE=two=words --edition app/2021 --no-debug-assertions app)
step theorem app --no-source-hashes "${logic[@]}" "${options[@]}" "$work/main.rt"
if ! fails step verdict app --mir "${logic[@]}" "$work/app.theorem" ||
    ! grep -qF 'was made with another' "$work/errors"; then
  cat "$work/errors"
  exit 1
fi
step verdict app --mir "${logic[@]}" "${options[@]}" "$work/app.theorem"
file=$work/app.verdict
head -n1 "$file" | grep -Ex 'rattle [0-9a-f]{16} proved-mir'
for text in x86_64-linux sysv '--feature green' '--env SAMPLE=two=words' '--edition 2021' '--no-debug-assertions'; do
  grep -aFq -- "$text" "$file"
done
"$verified" compile --baseline < "$file" > "$work/code"
[[ -s $work/code ]]
cp "$file" "$work/wrong"
printf X | dd of="$work/wrong" bs=1 seek=7 conv=notrunc status=none
reject 'another version of the compiler' "$work/wrong" --unproved
{ head -n1 "$file"; tail -n+2 "$work/raw"; } > "$work/swapped"
reject 'wrong MIR kind' "$work/swapped"
head -c -1 "$file" > "$work/truncated"
reject "isn't a file of MIR" "$work/truncated"

# A foreign function needs a library that has this type.
library=lib
echo '#[lang = "prelude"] pub mod prelude {} #[lang = "option"] pub enum Option<T> { None, Some(T) }' > "$work/lib.rt"
step interface lib "$work/lib.rt"
step contracts lib --no-source-hashes "${logic[@]}" "$work/lib.rt"
step theorem lib --no-source-hashes "${logic[@]}" --contracts "$work/lib.contracts" "$work/lib.rt"
cat > "$work/main.rt" <<'END'
unsafe extern "C" {
    #[total]
    #[link_name = "read_byte"]
    safe fn read() -> u8;
}
fn main() -> u8 { read() }
END
step theorem app --no-source-hashes "${logic[@]}" --interface "$work/lib.interface" --contracts "$work/lib.contracts" "$work/main.rt"
theorems=("$work/lib.theorem" "$work/app.theorem")
if ! fails step verdict app --mir --axiom app::other "${logic[@]}" "${theorems[@]}" ||
    ! grep -qF 'no `--axiom` allows' "$work/errors" || [[ -e $file || -e $file.axioms ]]; then
  cat "$work/errors"
  exit 1
fi
step verdict app --mir --axiom app::read "${logic[@]}" "${theorems[@]}"
head -n1 "$file" | grep -Ex 'rattle [0-9a-f]{16} conditional-mir'
grep -Fxq 'axiom app::read, of the symbol `read_byte`' "$file.axioms"
# Compare the complete embedded list with the sidecar, including each contract.
offset=$(grep -aboF -m1 'this verdict is conditional:' "$file" | cut -d: -f1)
cmp -n "$(wc -c < "$file.axioms")" "$file" "$file.axioms" "$offset" 0
rm "$file.axioms"
reject 'conditional-mir' "$file"
reject 'conditional-mir' "$file" --unproved
