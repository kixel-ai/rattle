#!/bin/bash
# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# An ordering that a call doesn't name has to be proved legal. `library/threads/orderings` has those that calls name.
source "$(dirname "$0")/steps.sh"
library=core

proving_step() {
  step "$@" "${logic[@]}" --checked-logic "$work/core.logic"
}

core=$(dirname "$0")/../../library/core
step logic core "${logic[@]}"
step interface core "$core/src/lib.rt"
proving_step contracts core "$core/src/lib.rt" $(find -L "$core/specs" -name '*.antt' -printf '--antt %P=%p\n') \
  $(find -L "$core/proofs" -path '*/proofs/Impls*.antt' -printf '--antt ../proofs/%P=%p\n')

echo 'pub from Rattle.core.specs.Threads.Atomic use IsFailureOrder, IsFenceOrder, IsLoadOrder, IsStoreOrder' \
  > "$work/specs.antt"
# Without a tactic a legal ordering would be refused too.
echo 'pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic' > "$work/Lib.antt"
source=(--interface "$work/core.interface" --contracts "$work/core.contracts" "$work/app.rt" --antt "Lib.antt=$work/specs.antt")

# app ITEMS
app() {
  echo "use core::sync::atomic::{AtomicU32, Ordering, compiler_fence, fence}; $1" > "$work/app.rt"
  proving_step contracts app "${source[@]}" &&
    proving_step theorem app "${source[@]:0:5}" --contracts "$work/app.contracts" --antt "Lib.antt=$work/Lib.antt"
}

# refused GOAL ITEMS
refused() {
  if ! fails app "$2" || ! grep -q -- "$1.*requires" "$work/errors"; then
    echo "expected an open goal of $1: $2"
    cat "$work/errors"
    exit 1
  fi
}

at='n: &AtomicU32'
refused load "pub fn f($at) -> u32 { let order = Ordering::Release; n.load(order) }"
refused load "const ORDER: Ordering = Ordering::AcqRel; pub fn f($at) -> u32 { n.load(ORDER) }"
refused load "pub fn f($at, order: Ordering) -> u32 { n.load(order) }"
refused store "pub fn f($at) { let order = Ordering::Acquire; n.store(1, order) }"
refused store "const ORDER: Ordering = Ordering::AcqRel; pub fn f($at) { n.store(1, ORDER) }"
refused store "pub fn f($at, order: Ordering) { n.store(1, order) }"
refused compare_exchange "pub fn f($at) { let order = Ordering::Release; let _ = n.compare_exchange(1, 2, Ordering::SeqCst, order); }"
refused compare_exchange "pub fn f($at, order: Ordering) { let _ = n.compare_exchange(1, 2, order, order); }"
refused fence 'pub fn f() { let order = Ordering::Relaxed; fence(order) }'
refused compiler_fence 'pub fn f(order: Ordering) { compiler_fence(order) }'

# A failure's ordering may be stronger than its success's.
app "
pub fn loads($at, order: Ordering) -> u32 requires { specs.IsLoadOrder order } { n.load(order) }
pub fn stores($at, order: Ordering) requires { specs.IsStoreOrder order } { n.store(1, order) }
pub fn fences(order: Ordering) requires { specs.IsFenceOrder order } { fence(order) }
pub fn exchanges($at, order: Ordering) requires { specs.IsFailureOrder order } {
    let _ = n.compare_exchange(1, 2, Ordering::Relaxed, Ordering::Acquire);
    let _ = n.compare_exchange(1, 2, Ordering::Release, Ordering::Acquire);
    let success = Ordering::Release;
    let _ = n.compare_exchange(1, 2, success, order);
}"
