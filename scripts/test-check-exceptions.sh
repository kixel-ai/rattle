#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Exercise real macros in an isolated, query-only copy of a small package.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .tmp
work=$(mktemp -d "$PWD/.tmp/exceptions.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{scripts,rattle/{compiler,tools,logic/src,library/bump},antt}
cp scripts/check-exceptions.sh scripts/check_exceptions.py "$work/scripts/"
cp -R rattle/{.bazelversion,MODULE.bazel,MODULE.bazel.lock,bazel} "$work/rattle/"
cp -R rattle/library/bump/{BUILD.bazel,src} "$work/rattle/library/bump/"
cp antt/Cargo.toml "$work/antt/"
cd "$work"
git init -q
# Never rebind the caller's Bazel server to the temporary workspace.
printf -v BAZEL 'bazel --output_base=%q' "$work/output"
export BAZEL
trap '(cd "$work/rattle" && bazel --output_base="$work/output" shutdown); rm -rf "$work"' EXIT
touch rattle/{compiler,tools}/BUILD.bazel
touch rattle/logic/BUILD.bazel rattle/logic/src/Lib.antt
mkdir -p .agents/skills .claude/skills skills/demo
printf '%s\n' --- 'name: demo' 'description: Demo' --- > skills/demo/SKILL.md
ln -s ../../skills/demo .agents/skills/demo

check=scripts/check-exceptions.sh
refuses() {
    if "$check" "${@:2}" >log 2>&1 || ! grep -Fq -- "$1" log; then
        cat log >&2
        echo "expected refusal: $1" >&2
        exit 1
    fi
}

pkg=rattle/library/bump
src=$pkg/src/lib.rt
cat >> "$src" <<'RT'
// extern "Rust" { fn comment(); }
/* /* #[opaque_pointer] */ #![dialect(Rust)] */
const MESSAGE: &str = "use #![dialect(Rust)]";
unsafe extern "Rust" { pub type Existing; }
RT
echo '-- axiom pub ignored : Type 0' > "$pkg/Lib.antt"
"$check" --write
"$check"
BAZEL=false "$check" --fast
grep -Fx "extern-rust $src Existing" rattle/exceptions.txt
if grep -F "$pkg/" rattle/exceptions.txt | grep -vF "extern-rust $src Existing"; then exit 1; fi
cp "$src" original
change() {
    { cat original; echo "$1"; } > "$src"
    refuses "+$2" --fast
    cp original "$src"
}
change '#![dialect(Rust)]' "rust-dialect $src"
change '#[opaque_pointer]' "opaque-pointer $src"
change 'unsafe extern "C" { fn call(); }' "extern-c $src call"
sed 's/type Existing;/type Existing; pub safe fn extra() total_if { ⊤ };/' original > "$src"
refuses "+extern-rust $src extra"
sed '/type Existing/d' original > "$src"
refuses "-extern-rust $src Existing"
cp original "$src"

touch "$pkg/src/new.rs"
refuses "+rust-source $pkg/src/new.rs"
rm "$pkg/src/new.rs"
echo 'axiom pub new : Type 0' >> "$pkg/Lib.antt"
refuses "+antt-axiom $pkg/Lib.antt new"
rm "$pkg/Lib.antt"
echo '{"axioms":["Prim.Axiom.ac"]}' > "$pkg/antt-project.json"
refuses "+project-axiom $pkg/antt-project.json Prim.Axiom.ac"
rm "$pkg/antt-project.json"
mkdir -p rattle/{tests/{library,dialect,ffi,errors/dialect},examples/demo}
touch rattle/tests/{dialect,ffi,errors/dialect}/ignored.rs
echo '#![dialect(Rust)]' > rattle/tests/library/first.rt
refuses '+rust-dialect rattle/tests/library/first.rt' --fast
touch rattle/examples/demo/first.rs
refuses '+rust-source rattle/examples/demo/first.rs' --fast
"$check" --write
# One more and one fewer are two changes.
mv rattle/tests/library/{first,second}.rt
refuses '+rust-dialect rattle/tests/library/second.rt' --fast
grep -Fxq -- '-rust-dialect rattle/tests/library/first.rt' log
mv rattle/tests/library/{second,first}.rt
cat >> rattle/logic/BUILD.bazel <<'BUILD'
load("//bazel:antt.bzl", "antt_library")
antt_library(name = "logic", axioms = ["Prim.Axiom.lem"])
BUILD
cat >> "$pkg/BUILD.bazel" <<'BUILD'
load("//bazel:rules.bzl", "rattle_binary", "rattle_test")
rattle_library(name = "second", unproved = ["skip" + "-me"], unproved_tests = ["extra"], axioms = ["Prim.Axiom.ac"])
rattle_library(name = "third", proved = False)
rattle_binary(name = "hosted", cc_deps = [], proved = False, unproved = ["other"])
rattle_test(name = "third_test", crate = ":third", proved = False)
BUILD
BAZEL=false "$check" --fast
refuses '+unproved-module //library/bump:second skip-me'
grep -Fxq '+unproved-test //library/bump:second extra' log
grep -Fxq '+build-axiom //logic:logic Prim.Axiom.lem' log
grep -Fxq '+build-axiom //library/bump:second Prim.Axiom.ac' log
grep -Fxq '+unproved-target //library/bump:third' log
grep -Fxq '+unproved-module //library/bump:hosted other' log
grep -Fxq '+unproved-target //library/bump:third_test' log
"$check" --write
"$check"
BAZEL=false "$check" --fast
if grep -E 'rattle/tests/(dialect|ffi|errors)|unproved-test .* skip-me' rattle/exceptions.txt; then exit 1; fi
if grep -E '\.(dev|tests|crate|shims)\b|_harness' rattle/exceptions.txt; then exit 1; fi
printf '\xff' >> "$src"
refuses 'invalid start byte' --write
cp original "$src"

"$check" --fast
for key in overflow-checks debug-assertions; do
    sed "s/^$key = true/$key = false/" antt/Cargo.toml > bad
    mv antt/Cargo.toml good
    mv bad antt/Cargo.toml
    refuses "$key = true" --fast
    mv good antt/Cargo.toml
done
mv skills/demo skills/moved
refuses '.agents/skills/demo/SKILL.md' --fast
echo 'Exception checks passed'
