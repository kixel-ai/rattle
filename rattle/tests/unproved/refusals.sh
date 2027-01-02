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
    local options=()
    case $1 in logic | link | imports | export | interpret) ;; *) [[ " ${*:3} " == *" --library-crates "* ]] || options=(--library-crates core) ;; esac
    [[ " ${*:3} " == *" --output "* ]] || options+=(--output "$2.$1")
    [[ " ${*:3} " == *" --crate-name "* ]] || options+=(--crate-name "$2")
    "$rattle" "$1" "${options[@]}" "${@:3}"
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
refuses "doesn't take \`--incremental\`" verdict --incremental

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
rm app.object app.link app.mir
for option in '--feature ap/x' '--env ap/X=1' '--no-debug-assertions ap' '--edition ap/2021'; do
    for step in interface codegen-interface shims 'mir --unproved' expand bodies test-list contract-list 'object --unproved --baseline'; do
        refuses "this step's crate is \`app\`" $step $option app.rt
    done
done

# Each step says so of an option that only others read.
for step in build interface codegen-interface shims mir bodies export object imports link \
    expand logic contracts theorem typing verdict test-list contract-list; do
    extra=()
    case $step in build | link | mir | object) extra=(--unproved) ;; esac
    refuses "\`$step\` doesn't take \`--seed\`" $step "${extra[@]}" --seed 1
done
for words in 'interpret --threads 1' 'export --threads 1' 'link --unproved --search-depth 9' 'imports --stack-size 65536' \
    'object --unproved --tests' 'mir --unproved --no-source-hashes' 'test-list --tests' 'typing --only main' 'contracts --trial' 'interface --diagnostic-format text'; do
    refuses "doesn't take" $words
done

# Of two values, neither is ignored.
for words in 'mir --output x --output x' 'mir --crate-name x --crate-name x' 'mir --max-type-depth 9 --max-type-depth 9' \
    'verdict --processor x86-64-v3 --processor x86-64-v3' 'object -O3 --profile x --profile x' \
    'theorem --max-proof-steps 9 --max-proof-steps 9'; do
    refuses 'only once' $words
done
refuses 'duplicate `--env` key `X`' mir --env app/X=1 --env app/X=2 app.rt
refuses 'duplicate `--edition`' mir --edition app/2021 --edition app/2024 app.rt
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
refuses 'would overwrite' object --unproved -O3 --profile core.rtc --output core.rtc app.rt
cmp core.rtc core.codegen-interface

# A stream or a device takes the output as it comes, and nothing replaces it. A link to one is no different.
echo 'macro_rules! make { () => { fn made() -> u8 { 7 } }; } make!(); fn main() -> u8 { made() }' > made.rt
step expand app --output expanded "${below[@]}" made.rt
[[ -s expanded ]]
step expand app --output /dev/null "${below[@]}" made.rt
[[ -c /dev/null ]]
step expand app --output /dev/stdout "${below[@]}" made.rt | cmp - expanded
echo before > shown
step expand app --output /dev/stdout "${below[@]}" made.rt >> shown
cmp shown <(echo before; cat expanded)
[[ -L /dev/stdout ]]
ln -s /dev/null nowhere
step expand app --output nowhere "${below[@]}" made.rt
[[ -L nowhere && ! -s nowhere ]]

# A link to a file is replaced, and the file is left alone. A folder is refused, and an executable needs a file.
cp expanded target
ln -s target link
step interface app --output link "${below[@]}" app.rt
[[ ! -L link ]]
cmp target expanded
mkdir folder
ln -s folder to_folder
for path in folder to_folder; do
    refuses "$path isn't a regular file" expand --output $path "${below[@]}" made.rt
done
[[ -L to_folder && -z $(ls folder) ]]
refuses "/dev/null isn't a regular file" build --unproved --output /dev/null "core=$core" app=app.rt,core
refuses "/dev/stdout isn't a regular file" build --unproved --output /dev/stdout "core=$core" app=app.rt,core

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
