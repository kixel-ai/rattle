#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# Steps that produce code without a verdict require --unproved.
set -euo pipefail

rattle=$(realpath -s "$RATTLE")
core=$(realpath -s "$(dirname "$0")/../../library/core/src/lib.rt")
mkdir -p "$1"
cd "$1"

# step STEP CRATE ARGUMENT...
step() {
    "$rattle" "$1" --crate-name "$2" --library-crates core --output "$2.$1" "${@:3}"
}

# refuses MESSAGE STEP ARGUMENT...
refuses() {
    ! step "$2" app "${@:3}" 2> errors && grep -qF "$1" errors || { echo "$2 should say: $1"; cat errors; exit 1; }
    [[ ! -e app.$2 ]]
}

# needs_flag STEP ARGUMENT...
needs_flag() {
    refuses 'needs `--unproved`' "$@"
    step "$1" app --unproved "${@:2}"
    [[ -x app.$1 ]]
}

echo 'fn main() -> u8 { 7 }' > app.rt
step interface core "$core"
step codegen-interface core "$core"
step object core --unproved --baseline "$core"
below=(--interface core.interface --codegen-interface core.codegen-interface)
refuses 'needs `--unproved`' mir "${below[@]}" app.rt
step mir app --unproved "${below[@]}" app.rt
[[ -s app.mir ]]
step bodies app "${below[@]}" app.rt
[[ -s app.bodies ]]
rm app.bodies
refuses 'only build, link, mir and object take `--unproved`' bodies --unproved "${below[@]}" app.rt
refuses 'needs `--unproved`' object --baseline "${below[@]}" app.rt
step object app --unproved --baseline "${below[@]}" app.rt
[[ -s app.object ]]

needs_flag build "core=$core" app=app.rt,core
needs_flag link {core,app}.object

# Only the build says which crates are the library's.
echo '#[lang = "prelude"] mod prelude {}' > prelude.rt
refuses 'only a crate in `--library-crates`' interface prelude.rt
rm app.build
for name in core os access heap global alloc std; do
    refuses 'only a crate in `--library-crates`' build --unproved --library-crates other "$name=app.rt" app=app.rt,$name
    refuses 'only a crate in `--library-crates`' interface --library-crates other --crate-name $name app.rt
done

# The flag can't skip a verdict.
refuses 'take `--unproved`' verdict --unproved

# No verdict rests on what an earlier build left in memory.
refuses 'needs `--unproved`' build --incremental
refuses 'takes `--incremental`' verdict --incremental

# The usage is no error, if it is asked for.
"$rattle" --help 2> errors | grep -q '^usage'
[[ ! -s errors ]]

# An option that would do nothing is refused.
for option in --sliced '--axiom Prim.Axiom.lem' '--interface core.interface' '--antt Lib.antt=x'; do
    refuses "doesn't take" build --unproved $option "core=$core" app=app.rt,core
done
for option in '--feature ap/x' '--env ap/X=1' '--no-debug-assertions ap' '--edition ap/2021'; do
    refuses "isn't a crate of this build" build --unproved $option "core=$core" app=app.rt,core
done
refuses "expected CRATE/YEAR" build --unproved --edition app/2016 "core=$core" app=app.rt,core

# Before 2024 the guard outlasts the variable that it borrows.
cat > late.rs << 'END'
struct Guard<'a>(&'a u8);
impl Drop for Guard<'_> {
    fn drop(&mut self) {}
}
fn main() -> u8 {
    let variable = 7;
    *Guard(&variable).0
}
END
refuses "doesn't live long enough" build --unproved --edition app/2021 "core=$core" app=late.rs,core
step build late --unproved --edition late/2024 "core=$core" late=late.rs,core

for name in '' _ 1a self crate super extern; do
    refuses 'crate' build --unproved "core=$core" "$name=app.rt,core" app=app.rt,core
done

# An output that names another file of the step is left alone.
cp core.codegen-interface core.rtc
refuses 'would overwrite' interface --codegen-interface core.rtc --codegen-output core.rtc app.rt
refuses 'would overwrite' logic --logic-hashes core.rtc --output core.rtc
refuses 'both outputs' interface --codegen-output core.rtc --output core.rtc app.rt
refuses 'both outputs' bodies --export-output app.rtg --output app.rtg app.rt
refuses 'would overwrite' bodies --interface app.rtg --export-output app.rtg app.rt
rm app.object
refuses 'would overwrite' object --unproved -O3 --profile core.rtc --output core.rtc app.rt
cmp core.rtc core.codegen-interface
echo keep > input
for option in --spec --antt --logic; do
    refuses 'would overwrite' theorem "$option" Lib=input --output input app.rt
done
refuses 'would overwrite' theorem --checked-logic input --output input app.rt
# A foreign axiom names a crate or item. Its image, not that name, is an input file.
refuses 'would overwrite' verdict --image input --axiom app --output input app.rt
refuses 'needs `--logic-hashes`' verdict --image image --axiom app --output app app.rt
refuses 'would overwrite' interface --spec Lib=core.rtc --codegen-output core.rtc app.rt
echo keep > out.axioms
echo keep > out.partial
refuses 'would overwrite' theorem --spec Lib=out.axioms --output out app.rt
refuses 'would overwrite' theorem --spec Lib.antt=./out.axioms --output out app.rt
refuses 'would overwrite' theorem --spec Lib=./input --output input app.rt
refuses 'would overwrite' theorem --spec Lib=input --output ./input app.rt
ln -s input link_to_input
refuses 'would overwrite' theorem --spec Lib=input --output link_to_input app.rt
rm link_to_input
ln -s . here
refuses 'would overwrite' theorem --spec Lib.antt=out.axioms --output here/out app.rt
refuses 'both outputs' interface --codegen-output ./core.rtc --output core.rtc app.rt
refuses 'both outputs' interface --codegen-output here/core.rtc --output core.rtc app.rt
refuses 'would overwrite' build --unproved --incremental --output out "core=$core" app=out.partial,core
refuses 'would overwrite' build --unproved --incremental --output out "core=$core" app=./out.partial,core
mkdir -p checked
echo keep > checked/libraries
ln -s checked checked_link
refuses 'would overwrite' theorem --checked-logic checked --output checked/libraries app.rt
refuses 'would overwrite' theorem --checked-logic ./checked --output checked/sub/out app.rt
refuses 'would overwrite' theorem --checked-logic checked --output checked_link/libraries app.rt
ln -s checked/new_out dangling_in_checked
refuses 'would overwrite' theorem --checked-logic checked --output dangling_in_checked app.rt
rm dangling_in_checked
# Sibling names sharing only a string prefix with --checked-logic are not inside it.
refuses 'needs `--logic-hashes`' theorem --checked-logic checked --output checked2 app.rt
rm checked_link here
for path in input out.axioms out.partial checked/libraries; do
    grep -qx keep "$path"
done

# The first crate with an error is the one that is reported, on any number of threads.
echo 'pub fn f() -> u8 { in_a_body }' > a.rt
echo 'pub fn g() -> InAnInterface { 2 }' > b.rt
echo 'mod missing;' > c.rt
for threads in 1 4; do
    refuses 'in_a_body' build --unproved --threads $threads "core=$core" a=a.rt,core b=b.rt,core c=c.rt,core app=app.rt,core,a,b,c
    refuses 'InAnInterface' build --unproved --threads $threads "core=$core" b=b.rt,core c=c.rt,core a=a.rt,core app=app.rt,core,a,b,c
done

# A baseline object includes the whole library. The native link needs a
# runtime routine only for a reached call. This fixture never runs the program.
cat > std.rt <<'END'
#[system_call = "io_uring_setup"]
unsafe fn raw_setup(entries: u32, params: usize) -> isize;
#[system_call = "io_uring_enter"]
unsafe fn raw_enter(fd: u32, submit: u32, wait: u32, flags: u32, sig: usize, len: usize) -> isize;
#[system_call = "io_uring_register"]
unsafe fn raw_register(fd: u32, op: u32, arg: usize, count: u32) -> isize;
pub fn setup() { unsafe { raw_setup(1, 0) }; }
pub fn enter() { unsafe { raw_enter(0, 0, 0, 0, 0, 0) }; }
pub fn register() { unsafe { raw_register(0, 22, 0, 1) }; }
pub fn ordinary() {}
END
library=(--library-crates core,std --interface core.interface --codegen-interface core.codegen-interface)
step interface std --codegen-output std.rtc "${library[@]}" std.rt
step object std --unproved --baseline "${library[@]}" std.rt

compile_caller() {
    echo "fn main() -> u8 { std::$1(); 0 }" > caller.rt
    step object app --unproved --baseline "${library[@]}" --interface std.interface --codegen-interface std.rtc caller.rt
}

compile_caller ordinary
step link app --unproved {core,std,app}.object
[[ -x app.link ]]
rm app.link
for call in setup enter register; do
    compile_caller "$call"
    refuses "\`std::$call\` can't be compiled: the backend has no code for a part of it yet" link --unproved {core,std,app}.object
done
