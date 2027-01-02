#!/bin/bash
# SPDX-License-Identifier: Apache-2.0

# Check the clauses themselves, before a foreign declaration needs a C layout or a linked image.
source "$(dirname "$0")/../steps.sh"
library=core,os,access,heap,global,alloc,std
options=("${logic[@]}" --checked-logic bazel/checked_linux_logic --interface library/core/core.rti --interface library/std/std.rti)
for crate in ${library//,/ }; do
    options+=(--contracts "library/$crate/$crate.contracts")
done

cat > "$work/app.rt" <<'RT'
use core::cell::{Cell, HasKey};
use core::convert::Infallible;
use std::sync::{KeyedMutex, Leveled, Mutex};

#[derive(Drop)]
pub struct Counted { id: u8, count: Cell<u8> }

#[derive(Drop)]
pub struct State { pub tag: u8 }

impl HasKey for State {
    ghost Key = { ℕ };
    ghost key = { λ state. state.tag };
}

pub fn id(x: Counted) -> u8 ensures { result ≡ x.id } { x.id }
pub fn unit(x: ()) ensures { result ≡ x } { x }
pub fn ok<T>(x: T) -> Result<T, Infallible> ensures { result ≡ Ok x } { Ok(x) }
pub fn leveled(x: Mutex<Cell<u8>, Leveled>) -> Mutex<Cell<u8>, Leveled> ensures { result ≡ x } { x }
pub fn keyed(m: KeyedMutex<State>) -> KeyedMutex<State> ensures { result ≡ m } { m }
RT
echo 'pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic' > "$work/Lib.antt"
step theorem app "${options[@]}" --antt "Lib.antt=$work/Lib.antt" "$work/app.rt"

# Each declaration has exactly one comparison. Check both operand orders and a constructed value.
# The library's `Equal` compares them in its own body.
types=(
    'core::cell::Cell<u8>' 'core::cell::RefCell<u8>' core::sync::atomic::AtomicU32
    'std::sync::Mutex<u8>' 'std::sync::RwLock<u8>' 'std::sync::Weak<u8>' core::task::Waker
    'std::rc::Weak<u8>' 'core::cell::OnceCell<u8>' 'core::cell::LazyCell<u8>' 'std::sync::LazyLock<u8>'
    'std::sync::OnceLock<u8>' 'core::sync::TakeOnce<u8>' 'extern "C" fn()' Nested
    "core::cell::CellRefDyn<'static, u8>" "core::cell::CellRefMutDyn<'static, u8>"
    "std::sync::MutexGuardDyn<'static, u8>" "std::sync::RwLockReadGuardDyn<'static, u8>"
    "std::sync::RwLockWriteGuardDyn<'static, u8>"
)
for kind in ordinary imported; do
    cat > "$work/app.rt" <<'RT'
ghost { from Rattle.core.specs.Traits.Clone use Equal };
#[derive(Drop)]
pub struct Nested { pub pair: (u8, Option<core::cell::Cell<u8>>) }
RT
    n=0
    for type in "${types[@]}"; do
        # C can pass references to these types. Most cannot cross the ABI by value.
        if [[ $kind == imported ]]; then type="&'static $type"; fi
        for clause in 'result ≡ a' 'a ≡ result' 'Some a ≡ Some b' 'a ≢ b' 'Equal a result'; do
            n=$((n + 1))
            signature="fn $kind$n(a: $type, b: $type) -> $type ensures { $clause }"
            if [[ $kind == imported ]]; then
                echo "unsafe extern \"C\" { pub safe $signature; }"
            else
                echo "pub $signature { b }"
            fi >> "$work/app.rt"
        done
    done
    if ! fails step contracts app "${options[@]}" "$work/app.rt" ||
        [[ $(grep -cF 'containing `Opaque`' "$work/errors") != "$n" ]]; then
        cat "$work/errors"
        exit 1
    fi
done

# A theorem also elaborates clauses that other crates cannot see.
cat > "$work/app.rt" <<'RT'
use core::cell::Cell;
ghost { from Rattle.core.specs.Traits.Clone use Equal };
fn private(a: Cell<u8>, b: Cell<u8>) -> Cell<u8> ensures { result ≡ a } { b }
fn helped(a: Cell<u8>, b: Cell<u8>) -> Cell<u8> ensures { Equal a result } { b }
pub fn caller(a: Cell<u8>) -> Cell<u8> {
    let f = |c: Cell<u8>| -> Cell<u8> ensures { result ≡ c } { c };
    f(a)
}
RT
if ! fails step theorem app "${options[@]}" --antt "Lib.antt=$work/Lib.antt" "$work/app.rt" ||
    [[ $(grep -cF 'containing `Opaque`' "$work/errors") != 3 ]]; then
    cat "$work/errors"
    exit 1
fi
