#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Fails if a compiler that writes only to its stage's folder can get a file out of it, if the crate graph
# differs from Bazel's, or if a stale compiler passes for a fresh one.

set -euo pipefail
cd "$(dirname "$0")/.."
source bootstrap/steps.sh
bootstrap/check-crate-graph.sh

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export RUN_UNDER=bash

# attempt COMMANDS: links with a compiler that runs them in its stage's folder.
attempt() {
  rm -rf "$work"/{stage,outside}
  mkdir "$work"/{stage,outside}
  touch "$work/outside/kept"
  echo "cd $work/stage; $1" > "$work/compiler"
  (link "$work/compiler" "$work/stage" program) 2> /dev/null || true
  [ "$(ls "$work/outside")" = kept ] && [ ! -x "$work/outside/kept" ] || { echo "this got out: $1" >&2; exit 1; }
}

attempt 'ln -s ../outside program; mkdir program.link'
attempt 'ln -s ../outside program; touch program.link'
attempt 'ln -s ../outside/kept program.link'

# //:bootstrapped takes only a compiler with this checkout's stamps.
echo stamps > "$work/expected"
printf '#!/bin/sh\necho stamps\n' > "$work/fresh"
printf '#!/bin/sh\necho others\n' > "$work/stale"
printf '#!/bin/sh\nexit 1\n' > "$work/older"
chmod +x "$work"/{fresh,stale,older}
bash bazel/check_compiler.sh "$work/fresh" "$work/expected" "$work/taken"
for compiler in stale older; do
  ! bash bazel/check_compiler.sh "$work/$compiler" "$work/expected" "$work/taken" 2> /dev/null ||
    { echo "a $compiler compiler was taken" >&2; exit 1; }
done

# A compiler's stamp covers its Rust, AnTT and the logic, and not the order or the place of its files.
stamp() {
  (cd "$work" && bash "$OLDPWD/bazel/hash_compiler.sh" "$@")
}
mkdir -p "$work"/{crate,build/crate}
echo a > "$work/crate/a.rt"
echo b > "$work/crate/b.rs"
cp "$work/crate/b.rs" "$work/build/crate/b.rs"
printf '%064d\n' 1 > "$work/antt"
printf '%064d\n' 2 > "$work/other"
first=$(stamp antt expected crate/a.rt crate/b.rs)
[ "$first" = "$(stamp antt expected build/crate/b.rs crate/a.rt)" ] || { echo "the stamp depends on order or place" >&2; exit 1; }
echo c >> "$work/crate/b.rs"
for changed in "antt expected crate/a.rt crate/b.rs" "other expected crate/a.rt build/crate/b.rs" \
  "antt other crate/a.rt build/crate/b.rs"; do
  [ "${first%% *}" != "$(stamp $changed | cut -d' ' -f1)" ] || { echo "the stamp misses a change: $changed" >&2; exit 1; }
done
